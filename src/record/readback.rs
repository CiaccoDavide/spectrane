use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Free,
    /// Copy recorded into an encoder that has not been submitted yet.
    Encoded,
    /// `map_async` issued; waiting for the GPU.
    Mapping,
}

struct Slot {
    buffer: wgpu::Buffer,
    state: SlotState,
    ready: Arc<AtomicBool>,
    repeats: u32,
}

/// A small ring of staging buffers that reads frames back from the GPU without stalling:
/// frame N is copied while frame N-1 or N-2 is still being mapped.
pub struct Readback {
    width: u32,
    height: u32,
    padded_bpr: u32,
    slots: Vec<Slot>,
    fifo: VecDeque<usize>,
    packed: Vec<u8>,
}

impl Readback {
    pub fn new(device: &wgpu::Device, width: u32, height: u32, count: usize) -> Self {
        let padded_bpr = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let slots = (0..count)
            .map(|i| Slot {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("readback-{i}")),
                    size: padded_bpr as u64 * height as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: SlotState::Free,
                ready: Arc::new(AtomicBool::new(false)),
                repeats: 0,
            })
            .collect();
        Self { width, height, padded_bpr, slots, fifo: VecDeque::new(), packed: vec![0; (width * height * 4) as usize] }
    }

    /// Records a copy of `texture` (must match the readback size, 4 bytes per pixel).
    /// `repeats` is how many video frames this capture stands for. Blocks on the GPU only
    /// if every slot is still in flight.
    pub fn capture(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        repeats: u32,
        sink: &mut dyn FnMut(&[u8], u32) -> Result<()>,
    ) -> Result<()> {
        let idx = match self.slots.iter().position(|s| s.state == SlotState::Free) {
            Some(i) => i,
            None => {
                self.wait_oldest(device, sink)?;
                self.slots.iter().position(|s| s.state == SlotState::Free).expect("slot freed")
            }
        };
        let slot = &mut self.slots[idx];
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &slot.buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.padded_bpr), rows_per_image: Some(self.height) },
            },
            wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
        );
        slot.state = SlotState::Encoded;
        slot.repeats = repeats;
        self.fifo.push_back(idx);
        Ok(())
    }

    /// Starts mapping every slot recorded since the last submit. Call right after `queue.submit`.
    pub fn after_submit(&mut self) {
        for slot in &mut self.slots {
            if slot.state == SlotState::Encoded {
                slot.state = SlotState::Mapping;
                slot.ready.store(false, Ordering::Release);
                let ready = slot.ready.clone();
                slot.buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                    if let Err(e) = r {
                        log::error!("readback map failed: {e}");
                    }
                    ready.store(true, Ordering::Release);
                });
            }
        }
    }

    /// Delivers finished frames in submission order without blocking.
    pub fn collect(&mut self, device: &wgpu::Device, sink: &mut dyn FnMut(&[u8], u32) -> Result<()>) -> Result<()> {
        let _ = device.poll(wgpu::PollType::Poll);
        while let Some(&idx) = self.fifo.front() {
            let slot = &self.slots[idx];
            if slot.state != SlotState::Mapping || !slot.ready.load(Ordering::Acquire) {
                break;
            }
            self.deliver(idx, sink)?;
        }
        Ok(())
    }

    /// Blocks until every in-flight frame has been delivered.
    pub fn flush(&mut self, device: &wgpu::Device, sink: &mut dyn FnMut(&[u8], u32) -> Result<()>) -> Result<()> {
        self.after_submit();
        while !self.fifo.is_empty() {
            self.wait_oldest(device, sink)?;
        }
        Ok(())
    }

    fn wait_oldest(&mut self, device: &wgpu::Device, sink: &mut dyn FnMut(&[u8], u32) -> Result<()>) -> Result<()> {
        let Some(&idx) = self.fifo.front() else { return Ok(()) };
        if self.slots[idx].state == SlotState::Encoded {
            anyhow::bail!("readback ring full before submit; call after_submit() each frame");
        }
        while !self.slots[idx].ready.load(Ordering::Acquire) {
            device.poll(wgpu::PollType::wait_indefinitely())?;
        }
        self.deliver(idx, sink)
    }

    fn deliver(&mut self, idx: usize, sink: &mut dyn FnMut(&[u8], u32) -> Result<()>) -> Result<()> {
        self.fifo.pop_front();
        let row = (self.width * 4) as usize;
        let slot = &mut self.slots[idx];
        {
            let data = slot.buffer.slice(..).get_mapped_range().map_err(|e| anyhow::anyhow!("mapping readback buffer: {e:?}"))?;
            for (y, dst) in self.packed.chunks_exact_mut(row).enumerate() {
                let start = y * self.padded_bpr as usize;
                dst.copy_from_slice(&data[start..start + row]);
            }
        }
        slot.buffer.unmap();
        slot.state = SlotState::Free;
        let repeats = slot.repeats;
        sink(&self.packed, repeats)
    }
}

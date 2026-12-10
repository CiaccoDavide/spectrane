//! Freehand exclude mask: white keeps video, black makes it transparent.

use std::path::Path;

use anyhow::{Context, Result};

pub const MASK_WIDTH: u32 = 512;
pub const MASK_HEIGHT: u32 = 288;

/// CPU + GPU R8 exclude mask painted in UV space.
pub struct ExcludeMask {
    pub width: u32,
    pub height: u32,
    /// 255 = keep video, 0 = exclude (show generated).
    pub data: Vec<u8>,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    pub dirty: bool,
}

impl ExcludeMask {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with_size(device, MASK_WIDTH, MASK_HEIGHT)
    }

    pub fn with_size(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("exclude-mask"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self { width, height, data: vec![255u8; (width * height) as usize], texture, view, dirty: true }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn clear(&mut self) {
        self.data.fill(255);
        self.dirty = true;
    }

    pub fn invert(&mut self) {
        for b in &mut self.data {
            *b = 255 - *b;
        }
        self.dirty = true;
    }

    /// Paint a disk in UV space. `erase` restores (keep); otherwise excludes.
    pub fn paint_disk(&mut self, uv: [f32; 2], radius_uv: f32, erase: bool) {
        let cx = uv[0].clamp(0.0, 1.0) * self.width as f32;
        let cy = uv[1].clamp(0.0, 1.0) * self.height as f32;
        let r = (radius_uv * self.width as f32).max(1.0);
        let r2 = r * r;
        let value = if erase { 255u8 } else { 0u8 };
        let x0 = ((cx - r).floor() as i32).max(0) as u32;
        let y0 = ((cy - r).floor() as i32).max(0) as u32;
        let x1 = ((cx + r).ceil() as u32).min(self.width);
        let y1 = ((cy + r).ceil() as u32).min(self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= r2 {
                    self.data[(y * self.width + x) as usize] = value;
                }
            }
        }
        self.dirty = true;
    }

    pub fn upload(&mut self, queue: &wgpu::Queue) {
        if !self.dirty {
            return;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width),
                rows_per_image: Some(self.height),
            },
            wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
        );
        self.dirty = false;
    }

    pub fn save_png(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let img = image::GrayImage::from_raw(self.width, self.height, self.data.clone()).context("building mask image")?;
        img.save(path).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    pub fn load_png(&mut self, queue: &wgpu::Queue, path: &Path) -> Result<()> {
        let img = image::open(path).with_context(|| format!("reading {}", path.display()))?.to_luma8();
        let (w, h) = img.dimensions();
        for y in 0..self.height {
            for x in 0..self.width {
                let sx = (x as f32 / self.width as f32 * w as f32) as u32;
                let sy = (y as f32 / self.height as f32 * h as f32) as u32;
                let sx = sx.min(w.saturating_sub(1));
                let sy = sy.min(h.saturating_sub(1));
                self.data[(y * self.width + x) as usize] = img.get_pixel(sx, sy).0[0];
            }
        }
        self.dirty = true;
        self.upload(queue);
        Ok(())
    }
}

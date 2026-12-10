use crate::render::targets::RenderTarget;

/// GPU-resident RGBA8 video frame that SourceCompositor samples.
pub struct VideoTexture {
    pub target: RenderTarget,
    pub width: u32,
    pub height: u32,
}

impl VideoTexture {
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let target = RenderTarget::new(
            device,
            "video-frame",
            width,
            height,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::COPY_DST,
        );
        Self { target, width, height }
    }

    pub fn ensure_size(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if width == self.width && height == self.height {
            return;
        }
        *self = Self::new(device, width, height);
    }

    pub fn upload_rgba(&self, queue: &wgpu::Queue, width: u32, height: u32, rgba: &[u8]) {
        if rgba.len() < (width * height * 4) as usize {
            return;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }

    pub fn clear_black(&self, queue: &wgpu::Queue) {
        let px = (self.width * self.height * 4) as usize;
        let zeros = vec![0u8; px];
        self.upload_rgba(queue, self.width, self.height, &zeros);
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.target.view
    }
}

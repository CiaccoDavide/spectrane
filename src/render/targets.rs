pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Final tonemapped frame, also what gets captured for video. sRGB-encoded RGBA bytes.
pub const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct RenderTarget {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    width: u32,
    height: u32,
}

impl RenderTarget {
    pub fn new(device: &wgpu::Device, label: &str, width: u32, height: u32, format: wgpu::TextureFormat, extra: wgpu::TextureUsages) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | extra,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self { texture, view, width, height }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn hdr(device: &wgpu::Device, label: &str, width: u32, height: u32) -> Self {
        Self::new(device, label, width, height, HDR_FORMAT, wgpu::TextureUsages::empty())
    }

    pub fn depth(device: &wgpu::Device, width: u32, height: u32) -> Self {
        Self::new(device, "depth", width, height, DEPTH_FORMAT, wgpu::TextureUsages::empty())
    }
}

/// Two HDR targets that swap roles every frame (read previous, write next).
pub struct PingPong {
    pub targets: [RenderTarget; 2],
    pub current: usize,
}

impl PingPong {
    pub fn new(device: &wgpu::Device, label: &str, width: u32, height: u32) -> Self {
        Self { targets: [RenderTarget::hdr(device, label, width, height), RenderTarget::hdr(device, label, width, height)], current: 0 }
    }

    pub fn read(&self) -> &RenderTarget {
        &self.targets[self.current]
    }

    pub fn write(&self) -> &RenderTarget {
        &self.targets[1 - self.current]
    }

    pub fn swap(&mut self) {
        self.current = 1 - self.current;
    }
}

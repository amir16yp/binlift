//! Putting finished pictures on the screen: the picture becomes a texture,
//! drawn over as much of the window as keeps its shape.

const SHADER: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

// One triangle that covers the whole viewport.
@vertex fn corner(@builtin(vertex_index) n: u32) -> Corner {
    let uv = vec2f(f32((n << 1u) & 2u), f32(n & 2u));
    return Corner(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment fn color(c: Corner) -> @location(0) vec4f {
    return vec4f(textureSample(picture, nearest, c.uv).rgb, 1.0);
}
";

pub struct Presenter {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    /// The texture of the last picture, its size, and what binds it.
    picture: Option<(wgpu::Texture, (u32, u32), wgpu::BindGroup)>,
}

impl Presenter {
    /// `target` is the window, `width` by `height` pixels.
    pub fn new(target: impl Into<wgpu::SurfaceTarget<'static>>, width: u32, height: u32) -> Result<Presenter, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(target).map_err(|e| e.to_string())?;
        let options = wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() };
        let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|e| e.to_string())?;
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("the graphics card cannot draw to this window")?;
        // The pixels are already what the screen is to show.
        let formats = surface.get_capabilities(&adapter).formats;
        config.format = formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).unwrap_or(config.format);
        // The caller keeps the time; do not wait for the screen as well.
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        surface.configure(&device, &config);

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("color"),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        Ok(Presenter { surface, device, queue, config, pipeline, sampler, picture: None })
    }

    /// Show `width * height` pixels, `0x00RRGGBB`, in a window that is
    /// `window` pixels in size. A frame the screen cannot take is skipped.
    pub fn show(&mut self, pixels: &[u32], width: usize, height: usize, window: (u32, u32)) -> Result<(), String> {
        let (window_width, window_height) = window;
        if window_width == 0 || window_height == 0 || width == 0 || height == 0 {
            return Ok(());
        }
        if (self.config.width, self.config.height) != window {
            (self.config.width, self.config.height) = window;
            self.surface.configure(&self.device, &self.config);
        }
        let size = (width as u32, height as u32);
        if self.picture.as_ref().is_none_or(|p| p.1 != size) {
            self.picture = Some(self.texture(size));
        }
        let (texture, _, group) = self.picture.as_ref().expect("just made");
        let bytes: Vec<u8> = pixels[..width * height].iter().flat_map(|p| p.to_le_bytes()).collect();
        let extent = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 4), rows_per_image: None };
        self.queue.write_texture(texture.as_image_copy(), &bytes, layout, extent);

        use wgpu::CurrentSurfaceTexture as Current;
        let frame = match self.surface.get_current_texture() {
            Current::Success(frame) | Current::Suboptimal(frame) => frame,
            Current::Outdated | Current::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Current::Timeout | Current::Occluded => return Ok(()),
            Current::Validation => return Err("the graphics card refused the window".into()),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            let (ww, wh) = (window_width as f32, window_height as f32);
            let scale = (ww / width as f32).min(wh / height as f32);
            let (w, h) = (width as f32 * scale, height as f32 * scale);
            pass.set_viewport((ww - w) / 2.0, (wh - h) / 2.0, w, h, 0.0, 1.0);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        Ok(())
    }

    fn texture(&self, size: (u32, u32)) -> (wgpu::Texture, (u32, u32), wgpu::BindGroup) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Blue in the lowest byte, as the pixels are.
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        (texture, size, group)
    }
}

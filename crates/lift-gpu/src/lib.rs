//! A tiled rasterizer in compute shaders, shared by the consoles that draw 3D.
//!
//! A console describes each primitive by a record of words and supplies a WGSL
//! function `shade(record, x, y)` that changes the variables `color` and `depth`
//! of one pixel, reading its record from `prims` and anything else from `data`.
//! Pixels are words in whatever form the console likes. See `common.wgsl`.

use std::ops::Range;
use std::sync::OnceLock;

struct Device {
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
}

/// The one graphics card of the process, or why there is none to use.
fn device() -> Result<&'static Device, &'static str> {
    static DEVICE: OnceLock<Result<Device, String>> = OnceLock::new();
    let open = || {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|e| e.to_string())?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        Ok(Device { device, queue, name: format!("{} ({:?})", info.name, info.backend) })
    };
    DEVICE.get_or_init(open).as_ref().map_err(String::as_str)
}

/// The rows and columns a primitive may change, the upper ends not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Bounds {
    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn union(self, other: Bounds) -> Bounds {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => other,
            (_, true) => self,
            _ => Bounds {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            },
        }
    }

    pub fn overlaps(self, other: Bounds) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

pub const NOTHING: Bounds = Bounds { left: 0, top: 0, right: 0, bottom: 0 };

/// Primitives waiting to be drawn, all to one surface.
#[derive(Default)]
pub struct Batch {
    /// Words of one record.
    stride: usize,
    records: Vec<u32>,
    bounds: Vec<Bounds>,
    /// What the records refer to.
    pub data: Vec<u32>,
    /// The rows and columns that any of them may change.
    area: Bounds,
}

impl Default for Bounds {
    fn default() -> Self {
        NOTHING
    }
}

/// More than this and the lists of the tiles grow large.
const MOST: usize = 4096;

impl Batch {
    pub fn new(stride: usize) -> Batch {
        Batch { stride, ..Batch::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.bounds.is_empty()
    }

    /// Whether it should be drawn before more is added.
    pub fn is_full(&self) -> bool {
        self.bounds.len() >= MOST || self.data.len() >= 1 << 22
    }

    pub fn area(&self) -> Bounds {
        self.area
    }

    pub fn push(&mut self, record: &[u32], bounds: Bounds) {
        assert_eq!(record.len(), self.stride);
        if !bounds.is_empty() {
            self.records.extend_from_slice(record);
            self.bounds.push(bounds);
            self.area = self.area.union(bounds);
        }
    }

    pub fn clear(&mut self) {
        self.records.clear();
        self.bounds.clear();
        self.data.clear();
        self.area = NOTHING;
    }
}

/// A buffer that grows as needed.
struct Store {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
}

impl Store {
    fn new(device: &wgpu::Device, usage: wgpu::BufferUsages, size: u64) -> Store {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        Store { buffer, usage }
    }

    /// True if the buffer was replaced, and with it what it held.
    fn reserve(&mut self, device: &wgpu::Device, words: usize) -> bool {
        let size = (words.max(4) * 4) as u64;
        if size <= self.buffer.size() {
            return false;
        }
        *self = Store::new(device, self.usage, size.next_power_of_two());
        true
    }
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// The pixels being drawn to, a word each, `width` to a row.
pub struct Surface<'a> {
    pub width: u32,
    pub height: u32,
    pub color: &'a mut [u32],
    /// Empty without a depth buffer.
    pub depth: &'a mut [u32],
    /// The rows that changed since the last drawing. Others are still there.
    pub changed: Range<u32>,
}

pub struct Rasterizer {
    pipeline: wgpu::ComputePipeline,
    globals: Store,
    color: Store,
    depth: Store,
    records: Store,
    data: Store,
    bins: Store,
    staging: Store,
    /// Of the surface last drawn to, whose pixels the buffers hold.
    size: (u32, u32, bool),
}

impl Rasterizer {
    /// A rasterizer whose `shade` is defined by `source`.
    pub fn new(source: &str) -> Result<Rasterizer, String> {
        let gpu = device()?;
        let source = format!("{}\n{source}", include_str!("common.wgsl"));
        // A shader the card's driver refuses is an error, not a crash.
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            let details = pollster::block_on(module.get_compilation_info()).messages;
            let details: Vec<String> = details.iter().map(|m| format!("{:?}: {}", m.location, m.message)).collect();
            return Err(format!("{e}\n{}", details.join("\n")));
        }
        use wgpu::BufferUsages as Use;
        let storage = Use::STORAGE | Use::COPY_DST | Use::COPY_SRC;
        let store = |usage| Store::new(&gpu.device, usage, 16);
        Ok(Rasterizer {
            pipeline,
            globals: Store::new(&gpu.device, Use::UNIFORM | Use::COPY_DST, 32),
            color: store(storage),
            depth: store(storage),
            records: store(storage),
            data: store(storage),
            bins: store(storage),
            staging: store(Use::MAP_READ | Use::COPY_DST),
            size: (0, 0, false),
        })
    }

    /// The graphics card in use.
    pub fn adapter() -> Option<&'static str> {
        device().ok().map(|d| d.name.as_str())
    }

    /// Draw a batch, and empty it. The pixels of the rows it touched are
    /// brought back into `surface`.
    pub fn draw(&mut self, batch: &mut Batch, surface: Surface) {
        let Ok(gpu) = device() else { return };
        let (width, height) = (surface.width, surface.height);
        let area = Bounds {
            right: batch.area.right.min(width),
            bottom: batch.area.bottom.min(height),
            ..batch.area
        };
        if batch.is_empty() || area.is_empty() {
            batch.clear();
            return;
        }
        let pixels = width as usize * height as usize;
        let has_depth = !surface.depth.is_empty();
        let mut fresh = self.size != (width, height, has_depth);
        fresh |= self.color.reserve(&gpu.device, pixels);
        fresh |= self.depth.reserve(&gpu.device, if has_depth { pixels } else { 4 });
        self.size = (width, height, has_depth);

        let rows = if fresh { 0..height } else { surface.changed.start..surface.changed.end.min(height) };
        if !rows.is_empty() {
            let from = rows.start as usize * width as usize;
            let to = rows.end as usize * width as usize;
            let offset = from as u64 * 4;
            gpu.queue.write_buffer(&self.color.buffer, offset, &bytes(&surface.color[from..to]));
            if has_depth {
                gpu.queue.write_buffer(&self.depth.buffer, offset, &bytes(&surface.depth[from..to]));
            }
        }

        // The list of each tile the batch touches.
        let (tile_x, tile_y) = (area.left / 8, area.top / 8);
        let (tiles_x, tiles_y) = (area.right.div_ceil(8) - tile_x, area.bottom.div_ceil(8) - tile_y);
        let mut lists = vec![vec![]; (tiles_x * tiles_y) as usize];
        for (n, b) in batch.bounds.iter().enumerate() {
            let (right, bottom) = (b.right.min(width), b.bottom.min(height));
            if b.left >= right || b.top >= bottom {
                continue;
            }
            for y in b.top / 8..bottom.div_ceil(8) {
                for x in b.left / 8..right.div_ceil(8) {
                    lists[((y - tile_y) * tiles_x + x - tile_x) as usize].push(n as u32);
                }
            }
        }
        let mut bins = vec![0; 2 * lists.len()];
        for (tile, list) in lists.iter().enumerate() {
            (bins[2 * tile], bins[2 * tile + 1]) = (bins.len() as u32, list.len() as u32);
            bins.extend_from_slice(list);
        }

        let globals = [width, height, tile_x, tile_y, tiles_x, batch.stride as u32, has_depth as u32, 0];
        gpu.queue.write_buffer(&self.globals.buffer, 0, &bytes(&globals));
        for (store, words) in
            [(&mut self.records, &batch.records), (&mut self.data, &batch.data), (&mut self.bins, &bins)]
        {
            store.reserve(&gpu.device, words.len());
            if !words.is_empty() {
                gpu.queue.write_buffer(&store.buffer, 0, &bytes(words));
            }
        }

        let buffers = [&self.globals, &self.color, &self.depth, &self.records, &self.data, &self.bins];
        let entries: Vec<_> = buffers
            .iter()
            .enumerate()
            .map(|(n, s)| wgpu::BindGroupEntry { binding: n as u32, resource: s.buffer.as_entire_binding() })
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });

        // Bring back whole rows.
        let first = area.top as usize * width as usize;
        let count = (area.bottom - area.top) as usize * width as usize;
        let bytes_each = count as u64 * 4;
        self.staging.reserve(&gpu.device, count * 2);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(tiles_x, tiles_y, 1);
        }
        let offset = first as u64 * 4;
        encoder.copy_buffer_to_buffer(&self.color.buffer, offset, &self.staging.buffer, 0, bytes_each);
        if has_depth {
            encoder.copy_buffer_to_buffer(&self.depth.buffer, offset, &self.staging.buffer, bytes_each, bytes_each);
        }
        gpu.queue.submit([encoder.finish()]);

        let slice = self.staging.buffer.slice(..bytes_each * if has_depth { 2 } else { 1 });
        slice.map_async(wgpu::MapMode::Read, |result| result.expect("cannot read back from the graphics card"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics card stopped answering");
        {
            let mapped = slice.get_mapped_range().expect("just mapped");
            let mut words = mapped.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")));
            for (to, from) in surface.color[first..first + count].iter_mut().zip(words.by_ref()) {
                *to = from;
            }
            if has_depth {
                for (to, from) in surface.depth[first..first + count].iter_mut().zip(words) {
                    *to = from;
                }
            }
        }
        self.staging.buffer.unmap();
        batch.clear();
    }
}

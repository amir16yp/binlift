//! Composing 2D pictures in compute shaders.
//!
//! A video chip that draws a line at a time records, for each line, its
//! registers and its memory as they are then. The lines are all drawn together
//! when the picture is wanted. A console supplies a WGSL function `pixel(x, y)`;
//! see `lines.wgsl`.

use super::{bytes, device, Store};
use std::ops::Range;

/// Words of a page of video memory.
const PAGE: usize = 256;

pub struct Lines {
    pipeline: wgpu::ComputePipeline,
    width: usize,
    /// The video memory last handed over.
    memory: Vec<u32>,
    /// Where each of its pages is in `pages`, once a line has used it.
    held: Vec<Option<u32>>,
    pages: Vec<u32>,
    records: Vec<u32>,
    /// The row of each record, and the columns of it that count.
    rows: Vec<(usize, Range<usize>)>,
    stride: usize,
    registers: usize,
    globals: Store,
    record_store: Store,
    page_store: Store,
    output: Store,
    staging: Store,
}

impl Lines {
    /// A compositor of pictures `width` dots wide, whose `pixel` is defined by
    /// `source`.
    pub fn new(source: &str, width: usize) -> Result<Lines, String> {
        let gpu = device()?;
        let pipeline = super::pipeline(gpu, format!("{}\n{source}", include_str!("lines.wgsl")))?;
        use wgpu::BufferUsages as Use;
        let store = |usage| Store::new(&gpu.device, usage, 16);
        let input = Use::STORAGE | Use::COPY_DST;
        Ok(Lines {
            pipeline,
            width,
            memory: vec![],
            held: vec![],
            pages: vec![],
            records: vec![],
            rows: vec![],
            stride: 0,
            registers: 0,
            globals: Store::new(&gpu.device, Use::UNIFORM | Use::COPY_DST, 16),
            record_store: store(input),
            page_store: store(input),
            output: store(Use::STORAGE | Use::COPY_SRC),
            staging: store(Use::MAP_READ | Use::COPY_DST),
        })
    }

    /// Hand over the video memory as it is now, for the lines that follow. It
    /// has the same length every time.
    pub fn memory(&mut self, words: &[u32]) {
        if self.memory.len() != words.len() {
            assert!(self.rows.is_empty(), "the memory changed its size within a picture");
            self.memory = words.to_vec();
            self.held = vec![None; words.len().div_ceil(PAGE)];
            return;
        }
        for ((old, new), held) in self.memory.chunks_mut(PAGE).zip(words.chunks(PAGE)).zip(&mut self.held) {
            if old != new {
                old.copy_from_slice(new);
                *held = None;
            }
        }
    }

    /// Record the line of row `y`, with its registers.
    pub fn line(&mut self, y: usize, registers: &[u32]) {
        self.part(y, 0..self.width, registers);
    }

    /// Record some columns of row `y`, for a line whose registers change within
    /// it. The part from column 0 on comes first.
    pub fn part(&mut self, y: usize, columns: Range<usize>, registers: &[u32]) {
        let stride = 1 + registers.len() + self.held.len();
        assert!(self.rows.is_empty() || stride == self.stride, "lines differ in their number of registers");
        (self.stride, self.registers) = (stride, registers.len());
        for (chunk, held) in self.memory.chunks(PAGE).zip(&mut self.held) {
            if held.is_none() {
                *held = Some(self.pages.len() as u32);
                self.pages.extend_from_slice(chunk);
                self.pages.resize(self.pages.len().next_multiple_of(PAGE), 0);
            }
        }
        // A line drawn again replaces itself: the shader draws them in no order.
        let mut n = self.rows.len();
        if columns.start == 0 {
            for (i, row) in self.rows.iter_mut().enumerate().filter(|r| r.1 .0 == y) {
                row.1 = 0..0;
                n = n.min(i);
            }
        }
        if n == self.rows.len() {
            self.rows.push((y, columns));
            self.records.resize(self.rows.len() * stride, 0);
        } else {
            self.rows[n].1 = columns;
        }
        let record = &mut self.records[n * stride..][..stride];
        record[0] = y as u32;
        record[1..][..registers.len()].copy_from_slice(registers);
        for (to, held) in record[1 + registers.len()..].iter_mut().zip(&self.held) {
            *to = held.expect("just stored");
        }
    }

    /// Whether lines wait to be drawn.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Draw the recorded lines into their rows of `pixels`, and forget them.
    pub fn draw(&mut self, pixels: &mut [u32]) {
        let Ok(gpu) = device() else { return };
        if self.rows.is_empty() {
            return;
        }
        let words = self.rows.len() * self.width;
        let size = words as u64 * 4;
        self.record_store.reserve(&gpu.device, self.records.len());
        self.page_store.reserve(&gpu.device, self.pages.len());
        self.output.reserve(&gpu.device, words);
        self.staging.reserve(&gpu.device, words);
        let globals = [self.width as u32, self.stride as u32, self.registers as u32, 0];
        gpu.queue.write_buffer(&self.globals.buffer, 0, &bytes(&globals));
        gpu.queue.write_buffer(&self.record_store.buffer, 0, &bytes(&self.records));
        gpu.queue.write_buffer(&self.page_store.buffer, 0, &bytes(&self.pages));

        let buffers = [&self.globals, &self.record_store, &self.page_store, &self.output];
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
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(self.width.div_ceil(64) as u32, self.rows.len() as u32, 1);
        }
        encoder.copy_buffer_to_buffer(&self.output.buffer, 0, &self.staging.buffer, 0, size);
        gpu.queue.submit([encoder.finish()]);

        let slice = self.staging.buffer.slice(..size);
        slice.map_async(wgpu::MapMode::Read, |result| result.expect("cannot read back from the graphics card"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics card stopped answering");
        {
            let mapped = slice.get_mapped_range().expect("just mapped");
            for (row, (y, columns)) in mapped.chunks_exact(self.width * 4).zip(&self.rows) {
                let to = pixels[y * self.width..][..self.width][columns.clone()].iter_mut();
                for (to, from) in to.zip(row[columns.start * 4..].chunks_exact(4)) {
                    *to = u32::from_le_bytes(from.try_into().expect("four bytes"));
                }
            }
        }
        self.staging.buffer.unmap();
        self.rows.clear();
        self.records.clear();
        self.pages.clear();
        self.held.fill(None);
    }
}

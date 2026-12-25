//! Draws a frame on the graphics card. Anything that goes wrong returns `None`, and the
//! caller draws the same frame on the processor instead.
use crate::{Blend, Grain, Image, Pics, Seed, Splat, BINS, BLENDS};
use rayon::prelude::*;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}};

const TILE: usize = 16;
/// Buffer slots: painting uses 0 to 9, motion the rest. In each, settings come first and the last two are the result and its way back.
const MOTION: usize = 10;
/// Grain-tile pairs in one frame before the processor takes over (256 MB of indices).
const MOST: usize = 64 << 20;
/// Work per submission, so slower cards never hold Windows up long enough to be reset.
const BATCH: usize = 2 << 20;

/// Settings for a shader. Slots are named where the shader reads them.
pub(crate) type Block = ([[f32; 4]; 12], [[u32; 4]; 4]);

/// Everything about a frame except its pixels and grains. Slots are named in `paint.wgsl`.
pub(crate) struct Job<'a> {
    pub f: [[f32; 4]; 12], pub u: [[u32; 4]; 4], pub ages: &'a [f32], pub path: Vec<f32>,
    pub src: &'a Image, pub pics: Pics<'a>, pub ow: usize, pub oh: usize,
}

struct Gpu {
    device: wgpu::Device, queue: wgpu::Queue, paint: wgpu::ComputePipeline, motion: wgpu::ComputePipeline, bufs: [Option<wgpu::Buffer>; 15],
    bad: Arc<AtomicBool>, name: String, most: u64,
}
enum State { Untried(u32), Ready(Box<Gpu>), Off }
static STATE: Mutex<State> = Mutex::new(State::Untried(0));

/// wgpu's futures are ready at once on the desktop.
fn wait<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f); let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop { if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v } std::thread::yield_now() }
}

impl Gpu {
    fn open() -> Option<Self> {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle(); d.backends = if cfg!(target_os = "macos") { wgpu::Backends::METAL } else { wgpu::Backends::DX12 }; d.flags = wgpu::InstanceFlags::empty();
        let adapter = wait(wgpu::Instance::new(d).request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).ok()?;
        let info = adapter.get_info();
        // Shared graphics can be slower than the processor, so only a card of its own counts,
        // or an Apple chip, whose built-in graphics are fast but report themselves as shared.
        let apple = cfg!(target_os = "macos") && info.name.starts_with("Apple");
        if info.device_type != wgpu::DeviceType::DiscreteGpu && !apple { return None }
        let limits = adapter.limits(); let most = limits.max_buffer_size.min(limits.max_storage_buffer_binding_size as u64);
        let (device, queue) = wait(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })).ok()?;
        let bad = Arc::new(AtomicBool::new(false));
        let b = bad.clone(); device.on_uncaptured_error(Arc::new(move |_: wgpu::Error| b.store(true, Relaxed)));
        let b = bad.clone(); device.set_device_lost_callback(move |_, _| b.store(true, Relaxed));
        // One uniform block of settings, then storage buffers, the last of which is written.
        let build = |code: &str, slots: u32| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl((code.to_owned() + include_str!("common.wgsl")).into()) });
            let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..slots).map(|i| wgpu::BindGroupLayoutEntry { binding: i, visibility: wgpu::ShaderStages::COMPUTE, count: None,
                ty: wgpu::BindingType::Buffer { has_dynamic_offset: i == 0, min_binding_size: None,
                    ty: if i == 0 { wgpu::BufferBindingType::Uniform } else { wgpu::BufferBindingType::Storage { read_only: i != slots - 1 } } } }).collect();
            let bind = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bind)], immediate_size: 0 });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: Some(&layout), module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None })
        };
        let (paint, motion) = (build(include_str!("paint.wgsl"), 9), build(include_str!("motion.wgsl"), 4));
        let _ = device.poll(wgpu::PollType::Poll);
        (!bad.load(Relaxed)).then(|| Self { device, queue, paint, motion, bufs: Default::default(), bad, name: info.name, most })
    }

    /// A buffer of at least this size, reused between frames.
    fn fit(&mut self, i: usize, size: u64, usage: wgpu::BufferUsages) -> Option<wgpu::Buffer> {
        let size = size.max(256).next_multiple_of(256);
        if size > self.most { return None }
        if self.bufs[i].as_ref().is_none_or(|b| b.size() < size || b.size() > size * 4 + (1 << 20)) {
            self.bufs[i] = None;
            self.bufs[i] = Some(self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false }));
        }
        self.bufs[i].clone()
    }
    fn send(&mut self, i: usize, data: &[u8]) -> Option<()> {
        let kind = if i == 0 || i == MOTION { wgpu::BufferUsages::UNIFORM } else { wgpu::BufferUsages::STORAGE };
        let b = self.fit(i, data.len() as u64, kind | wgpu::BufferUsages::COPY_DST)?;
        let Some(size) = wgpu::BufferSize::new(data.len() as u64) else { return Some(()) };
        let mut view = self.queue.write_buffer_with(&b, 0, size)?;
        let mut rest = view.slice(..); let mut parts = vec![];
        for c in data.chunks(4 << 20) { let (a, b) = rest.split_at(c.len()); parts.push((a, c)); rest = b }
        parts.into_par_iter().for_each(|(mut to, from)| to.copy_from_slice(from));
        Some(())
    }

    /// Runs `batches` of (settings block, workgroups) on buffers `first..=last` and brings the last one back.
    fn run<T: bytemuck::Pod + Send + Sync>(&mut self, motion: bool, first: usize, last: usize, batches: &[u32], bytes: u64) -> Option<Vec<T>> {
        let out = self.fit(last, bytes, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC)?;
        let back = self.fit(last + 1, bytes, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST)?;
        if self.bad.load(Relaxed) { return None }
        let pipe = if motion { &self.motion } else { &self.paint };
        let entries: Vec<wgpu::BindGroupEntry> = (first..=last).map(|i| wgpu::BindGroupEntry { binding: (i - first) as u32, resource: if i == first {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: self.bufs[i].as_ref().unwrap(), offset: 0, size: wgpu::BufferSize::new(256) })
        } else { self.bufs[i].as_ref().unwrap().as_entire_binding() } }).collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &entries });
        for (i, n) in batches.iter().enumerate() {
            let mut enc = self.device.create_command_encoder(&Default::default());
            { let mut pass = enc.begin_compute_pass(&Default::default());
              pass.set_pipeline(pipe); pass.set_bind_group(0, &group, &[i as u32 * 256]); pass.dispatch_workgroups(*n, 1, 1); }
            if i + 1 == batches.len() { enc.copy_buffer_to_buffer(&out, 0, &back, 0, bytes) }
            self.queue.submit([enc.finish()]);
        }
        let ok = Arc::new(AtomicBool::new(false)); let k = ok.clone();
        back.map_async(wgpu::MapMode::Read, 0..bytes, move |r| k.store(r.is_ok(), Relaxed));
        let done = self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(20)) });
        if done.is_err() || !ok.load(Relaxed) || self.bad.load(Relaxed) { self.bad.store(true, Relaxed); return None }
        let v = { let view = back.get_mapped_range(0..bytes).ok()?; bytemuck::cast_slice::<u8, T>(&view).par_iter().copied().collect() };
        back.unmap();
        Some(v)
    }

    fn drift(&mut self, set: &Block, path: &[f32], seeds: &[[u32; 8]], each: usize) -> Option<Vec<f32>> {
        let size = 1 << 19; let mut params: Vec<u8> = vec![]; let mut batches = vec![];
        for from in (0..seeds.len()).step_by(size) {
            let mut u = set.1; u[0][3] = from as u32; batches.push((seeds.len() - from).min(size).div_ceil(64) as u32);
            params.extend_from_slice(bytemuck::cast_slice(&set.0)); params.extend_from_slice(bytemuck::cast_slice(&u));
        }
        self.send(MOTION, &params)?;
        self.send(MOTION + 1, bytemuck::cast_slice(seeds))?;
        self.send(MOTION + 2, bytemuck::cast_slice(path))?;
        self.run(true, MOTION, MOTION + 3, &batches, (seeds.len() * each * 4) as u64)
    }

    fn draw(&mut self, job: &Job, splats: &[[u32; 20]], starts: &[u32], list: &[u32]) -> Option<Image> {
        let (ow, oh) = (job.ow, job.oh); let bytes = (ow * oh * 16) as u64;
        let mut misc = Vec::with_capacity(3584 + BINS + 1 + job.path.len());
        for k in 0..7 { for h in 0..256 { let a = (k as f32 + h as f32 / 400.0) * 0.8976; misc.extend([a.cos(), a.sin()]) } }
        misc.extend_from_slice(job.ages); misc.resize(3584 + BINS + 1, 0.0); misc.extend_from_slice(&job.path);

        let tiles = starts.len() - 1; let mut batches = vec![]; let mut from = 0;
        while from < tiles {
            let mut to = from + 1;
            while to < tiles && to - from < 16384 && (starts[to + 1] - starts[from]) as usize <= BATCH { to += 1 }
            batches.push((from as u32, (to - from) as u32)); from = to;
        }
        let mut params: Vec<u8> = vec![];
        for b in &batches {
            let mut u = job.u; u[2][2] = b.0;
            params.extend_from_slice(bytemuck::cast_slice(&job.f)); params.extend_from_slice(bytemuck::cast_slice(&u));
        }
        self.send(0, &params)?;
        self.send(1, bytemuck::cast_slice(&job.src.px))?;
        // Both particle pictures share a buffer, one after the other.
        let empty: &[[f32; 4]] = &[]; let own = job.pics.grain.map_or(empty, |s| &s.px); let both = [own, job.pics.dust.map_or(empty, |s| &s.px)].concat();
        self.send(2, bytemuck::cast_slice(&both))?;
        self.send(7, job.pics.back.map_or(&[][..], |s| bytemuck::cast_slice(&s.px)))?;
        self.send(3, bytemuck::cast_slice(splats))?;
        self.send(4, bytemuck::cast_slice(starts))?;
        self.send(5, bytemuck::cast_slice(list))?;
        self.send(6, bytemuck::cast_slice(&misc))?;
        let counts: Vec<u32> = batches.iter().map(|b| b.1).collect();
        Some(Image { w: ow, h: oh, px: self.run(false, 0, 8, &counts, bytes)? })
    }
}

/// Lists, for every tile, the grains that touch it, keeping their painting order.
fn sort_into_tiles(splats: &[Splat], ow: usize, oh: usize) -> Option<(Vec<u32>, Vec<u32>)> {
    let (tw, th) = (ow.div_ceil(TILE), oh.div_ceil(TILE)); let n = tw * th;
    let span = |p: &Splat| (((p.x - p.reach).max(0.0) as usize / TILE, (((p.x + p.reach).ceil() as usize).min(ow) - 1) / TILE),
                            ((p.y - p.reach).max(0.0) as usize / TILE, (((p.y + p.reach).ceil() as usize).min(oh) - 1) / TILE));
    if splats.par_iter().map(|p| { let (x, y) = span(p); (x.1 - x.0 + 1) * (y.1 - y.0 + 1) }).sum::<usize>() > MOST { return None }
    let size = splats.len().div_ceil(32).max(4096);
    let mut counts: Vec<Vec<u32>> = splats.par_chunks(size).map(|c| {
        let mut v = vec![0; n];
        for p in c { let (x, y) = span(p); for j in y.0..=y.1 { for k in &mut v[j * tw + x.0..=j * tw + x.1] { *k += 1 } } }
        v
    }).collect();
    // Turn counts into where each group writes within each tile.
    let (mut starts, mut sum) = (Vec::with_capacity(n + 1), 0);
    for t in 0..n { starts.push(sum); for c in &mut counts { let k = c[t]; c[t] = sum; sum += k } }
    starts.push(sum);
    let list: Vec<AtomicU32> = (0..sum).into_par_iter().map(|_| AtomicU32::new(0)).collect();
    splats.par_chunks(size).zip(counts.par_iter_mut()).enumerate().for_each(|(g, (c, at))| for (i, p) in c.iter().enumerate() {
        let (x, y) = span(p);
        for j in y.0..=y.1 { for k in &mut at[j * tw + x.0..=j * tw + x.1] { list[*k as usize].store((g * size + i) as u32, Relaxed); *k += 1 } }
    });
    Some((starts, list.into_par_iter().map(AtomicU32::into_inner).collect()))
}

fn pack(p: &Splat, sx: f32, sy: f32) -> [u32; 20] {
    let (la, lb) = (p.ax[0].hypot(p.ax[1]).max(1e-4), p.ay[0].hypot(p.ay[1]).max(1e-4));
    let thin = (la / la.max(0.5)) * (lb / lb.max(0.5));
    let bright = matches!(p.blend, Blend::Add | Blend::Screen) || p.col[0].max(p.col[1]).max(p.col[2]) > p.col[3];
    let shape = if p.shape == Grain::Trail { 9 } else { crate::GRAINS.iter().position(|g| *g == p.shape).unwrap() as u32 };
    let blend = BLENDS.iter().position(|b| *b == p.blend).unwrap() as u32;
    let (home, c) = p.tex.map_or((p.mix, [la, 0.0, 0.0, 0.0]), |(h, c)| ([h[0] - sx, h[1] - sy], c));
    let flags = shape | blend << 4 | u32::from(p.tex.is_some()) << 8 | u32::from(p.contact) << 9 | u32::from(bright) << 10;
    let b = f32::to_bits;
    [b(p.x), b(p.y), b(p.reach), b(0.5 + p.soft), b(p.ax[0] / la), b(p.ax[1] / la), b(la.max(0.5) + p.soft), b(lb.max(0.5) + p.soft),
     b(p.col[0] * thin), b(p.col[1] * thin), b(p.col[2] * thin), b(p.col[3] * thin), b(home[0]), b(home[1]), p.id, flags, b(c[0]), b(c[1]), b(c[2]), b(c[3])]
}

fn lock() -> MutexGuard<'static, State> { STATE.lock().unwrap_or_else(|e| e.into_inner()) }
fn ready(state: &mut State) -> Option<&mut Gpu> {
    if let State::Untried(n) = *state {
        *state = match std::panic::catch_unwind(Gpu::open).ok().flatten() { Some(g) => State::Ready(Box::new(g)), None if n < 2 => State::Untried(n + 1), None => State::Off };
    }
    if let State::Ready(g) = state { Some(g) } else { None }
}
/// The card in use, if there is a suitable one.
pub fn name() -> Option<String> { ready(&mut lock()).map(|g| g.name.clone()) }

/// Uses the card, one caller at a time; other frames keep preparing on the processor meanwhile.
fn with<T>(f: impl FnOnce(&mut Gpu) -> Option<T>) -> Option<T> {
    let mut state = lock(); let g = ready(&mut state)?;
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(g)));
    let lost = r.is_err() || g.bad.load(Relaxed);
    if lost { *state = State::Untried(1) }
    r.ok().flatten().filter(|_| !lost)
}

/// Where each grain is at each moment asked for: `each` numbers per grain, three per moment.
pub(crate) fn drift(set: &Block, path: &[f32], seeds: &[Seed], each: usize) -> Option<Vec<f32>> {
    if seeds.is_empty() || ready(&mut lock()).is_none() { return None }
    let b = f32::to_bits;
    let packed: Vec<[u32; 8]> = seeds.par_iter().map(|g| [b(g.home[0]), b(g.home[1]), b(g.secs), g.kind, b(g.r[0]), b(g.r[1]), b(g.r[2]), b(g.r[3])]).collect();
    with(|g| g.drift(set, path, &packed, each))
}

pub(crate) fn paint(job: &Job, splats: &[Splat]) -> Option<Image> {
    if ready(&mut lock()).is_none() { return None }
    let (starts, list) = sort_into_tiles(splats, job.ow, job.oh)?;
    let (sx, sy) = (job.f[7][0], job.f[7][1]);
    let packed: Vec<[u32; 20]> = splats.par_iter().map(|p| pack(p, sx, sy)).collect();
    with(|g| g.draw(job, &packed, &starts, &list))
}

#[cfg(test)]
pub(crate) fn break_card() { if let Some(g) = ready(&mut lock()) { g.bad.store(true, Relaxed) } }

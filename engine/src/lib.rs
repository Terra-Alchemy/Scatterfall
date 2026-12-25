//! Scatterfall engine: a stateless layer-to-particle dissolve.
//! Every grain's position is a closed-form function of its age, so any frame can be
//! rendered alone, in any order, on any thread.
//! Images are premultiplied RGBA f32. Lengths are in output pixels, times in seconds.
use rayon::prelude::*;
pub mod looks;
pub mod gpu;

#[derive(Clone)]
pub struct Image { pub w: usize, pub h: usize, pub px: Vec<[f32; 4]> }
impl Image {
    pub fn new(w: usize, h: usize) -> Self { Self { w, h, px: vec![[0.0; 4]; w * h] } }
    /// Position in pixels, clamped to the edges.
    fn at(&self, x: f32, y: f32) -> [f32; 4] {
        let x = (x - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (a, b) = (self.px[y0 * self.w + x0], self.px[y0 * self.w + x1]);
        let (c, d) = (self.px[y1 * self.w + x0], self.px[y1 * self.w + x1]);
        std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order { Sweep, Radial, Patches, Scattered, Brightness, AlongPath, Inward }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grain { Chunk, Pixel, Disc, Mist, Shard, Sprite, Line, Triangle, Lens, /** Used for trails. */ Trail }
pub const GRAINS: [Grain; 9] = [Grain::Chunk, Grain::Pixel, Grain::Disc, Grain::Mist, Grain::Shard, Grain::Sprite, Grain::Line, Grain::Triangle, Grain::Lens];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blend { Normal, Add, Screen, Multiply, Overlay, Darken, Lighten }
pub const BLENDS: [Blend; 7] = [Blend::Normal, Blend::Add, Blend::Screen, Blend::Multiply, Blend::Overlay, Blend::Darken, Blend::Lighten];

/// Other pictures a frame can use: one for grains, one for dust, and what lies behind (already output-sized).
#[derive(Clone, Copy, Default)]
pub struct Pics<'a> { pub grain: Option<&'a Image>, pub dust: Option<&'a Image>, pub back: Option<&'a Image> }

/// How a grain's age is found.
#[derive(Clone)]
pub enum Clock {
    /// Age follows the amount itself: 100% is always an empty frame.
    Amount(f32),
    /// Grains keep moving once released. `samples` are (seconds, amount) in time order.
    /// `from_start` says the first sample is the start of the layer.
    Real { samples: Vec<(f32, f32)>, now: f32, from_start: bool },
}

#[derive(Clone)]
pub struct Settings {
    pub life: f32, pub life_vary: f32, pub seed: u32, pub time: f32, pub three_d: bool,
    pub order: Order, pub angle: f32, pub center: [f32; 2], pub raggedness: f32, pub clump: f32, pub detail: f32,
    pub explode: bool, pub blast: f32,
    pub grain: Grain, pub cell: f32, pub density: f32, pub size: f32, pub size_vary: f32, pub shrink: f32,
    pub fade_in: f32, pub fade: f32, pub tumble: f32, pub glitter: f32, pub glitter_rate: f32,
    pub tint: [f32; 3], pub tint_mix: f32, pub blend: Blend,
    pub dust: f32, pub dust_grain: Grain, pub dust_size: f32, pub dust_life: f32, pub dust_color: [f32; 3], pub dust_mix: f32,
    pub dust_glow: f32, pub dust_blend: Blend,
    pub wind: [f32; 3], pub gravity: f32, pub drag: f32, pub burst: f32,
    pub swirl: f32, pub swirl_scale: f32, pub swirl_rate: f32,
    pub wave: f32, pub wave_scale: f32, pub wave_rate: f32, pub wave_detail: u32, pub wave_drift: f32, pub wave_size: f32, pub wave_fade: f32,
    pub path_pull: f32, pub path_speed: f32, pub path_spread: f32, pub path_from_start: bool, pub path_in_turn: bool,
    pub lens: f32, pub depth: f32, pub focus: f32, pub defocus: f32, pub streak: f32,
    pub soft: f32, pub rim: f32, pub rim_width: f32, pub rim_color: [f32; 3], pub char: f32, pub rim_only: bool,
    /// Seconds the glow lingers in the gaps after the layer there has gone.
    pub afterglow: f32,
    pub shadow: f32, pub shadow_dist: f32, pub shadow_soft: f32, pub shadow_color: [f32; 3],
    /// Darkens whatever lies just behind each grain, only where something is there.
    pub contact: f32, pub contact_size: f32,
    pub grains_only: bool,
    /// Fine dust and embers have their own versions of these.
    pub dust_size_vary: f32, pub dust_life_vary: f32, pub dust_shrink: f32, pub dust_tumble: f32, pub dust_fade_in: f32, pub dust_fade: f32, pub dust_glitter: f32, pub dust_glitter_rate: f32,
    /// Fade shape: 0.5 is a straight line, lower lets go early, higher holds on. `fade_ease` rounds its ends.
    pub fade_curve: f32, pub fade_ease: f32,
    pub master: f32, pub opacity: f32, pub opacity_vary: f32, pub dust_opacity: f32, pub dust_opacity_vary: f32,
    pub ember: f32, pub ember_size: f32, pub ember_life: f32, pub ember_color: [f32; 3], pub ember_mix: f32, pub ember_glow: f32, pub ember_blend: Blend,
    /// 0 keeps the grain's own colour in the picture's outline; 1 shows the picture's colours.
    pub pic_mix: f32, pub pic_size: f32, pub dust_pic_mix: f32, pub dust_pic_size: f32,
    pub rim_blend: Blend, pub grain_rim_blend: Blend, pub dust_rim_blend: Blend,
    /// Sideways sway along a guide path, turns around it, and the length one sway or turn takes.
    pub path_curve: f32, pub path_twist: f32, pub path_wave: f32,
    pub trail: f32, pub trail_len: f32,
    /// Motion blur covers `streak * shutter / 360` of a frame lasting `frame` seconds, in `blur_steps` pieces.
    pub shutter: f32, pub frame: f32, pub blur_steps: u32,
    /// Shadows darken only other grains and the layer, not empty space.
    pub shadow_on_grains: bool,
    /// Wears the corners off rough chunks: 0 leaves them cut, 1 makes them round.
    pub round: f32,
    /// Faint specks shaken loose just ahead of the edge, thrown every way.
    pub stray: f32, pub stray_life: f32, pub stray_spread: f32, pub stray_opacity: f32, pub stray_size: f32, pub stray_glow: f32,
    /// Seconds a grain clings on before it is really moving.
    pub cling: f32,
    /// Darkens the middle of each grain, out to this share of its size.
    pub core: f32, pub core_size: f32,
    pub shadow_angle: f32, pub nook: f32, pub nook_size: f32, pub nook_dist: f32, pub nook_angle: f32,
    /// 0 preview to 3 best.
    pub quality: u32, pub auto_size: bool,
}
impl Default for Settings {
    fn default() -> Self { Self {
        life: 1.6, life_vary: 0.5, seed: 1, time: 0.0, three_d: true,
        order: Order::Sweep, angle: 0.0, center: [0.0; 2], raggedness: 0.35, clump: 90.0, detail: 0.5,
        explode: false, blast: 700.0,
        grain: Grain::Chunk, cell: 5.0, density: 1.0, size: 1.0, size_vary: 0.6, shrink: 0.5,
        fade_in: 0.0, fade: 0.5, tumble: 1.0, glitter: 0.0, glitter_rate: 6.0,
        tint: [1.0; 3], tint_mix: 0.0, blend: Blend::Normal,
        dust: 1.0, dust_grain: Grain::Disc, dust_size: 1.6, dust_life: 1.2, dust_color: [1.0, 0.45, 0.1], dust_mix: 0.0,
        dust_glow: 1.0, dust_blend: Blend::Normal,
        wind: [260.0, -120.0, 0.0], gravity: 0.0, drag: 0.6, burst: 40.0,
        swirl: 50.0, swirl_scale: 120.0, swirl_rate: 0.4,
        wave: 60.0, wave_scale: 420.0, wave_rate: 0.25, wave_detail: 2, wave_drift: 0.0, wave_size: 0.0, wave_fade: 0.0,
        path_pull: 0.0, path_speed: 500.0, path_spread: 40.0, path_from_start: false, path_in_turn: false,
        lens: 1200.0, depth: 0.0, focus: 0.0, defocus: 0.0, streak: 0.0,
        soft: 0.02, rim: 0.0, rim_width: 0.06, rim_color: [1.0, 0.45, 0.1], char: 0.0, rim_only: false, afterglow: 0.0,
        shadow: 0.0, shadow_dist: 6.0, shadow_soft: 4.0, shadow_color: [0.0; 3], contact: 0.0, contact_size: 8.0,
        grains_only: false,
        dust_size_vary: 0.6, dust_life_vary: 0.5, dust_shrink: 0.5, dust_tumble: 1.0, dust_fade_in: 0.0, dust_fade: 0.5, dust_glitter: 0.0, dust_glitter_rate: 6.0,
        fade_curve: 0.5, fade_ease: 0.0, master: 1.0, opacity: 1.0, opacity_vary: 0.0, dust_opacity: 1.0, dust_opacity_vary: 0.0,
        ember: 0.0, ember_size: 3.0, ember_life: 0.8, ember_color: [1.0, 0.45, 0.08], ember_mix: 1.0, ember_glow: 2.0, ember_blend: Blend::Add,
        pic_mix: 1.0, pic_size: 1.0, dust_pic_mix: 1.0, dust_pic_size: 1.0, rim_blend: Blend::Add, grain_rim_blend: Blend::Add, dust_rim_blend: Blend::Add,
        path_curve: 0.0, path_twist: 0.0, path_wave: 800.0, trail: 0.0, trail_len: 0.4, shutter: 180.0, frame: 0.04, blur_steps: 1,
        round: 0.0, stray: 0.0, stray_life: 0.35, stray_spread: 1.4, stray_opacity: 0.65, stray_size: 0.8, stray_glow: 0.35, cling: 0.0, core: 0.0, core_size: 0.8, shadow_on_grains: false, shadow_angle: std::f32::consts::FRAC_PI_4, nook: 0.0, nook_size: 8.0, nook_dist: 6.0, nook_angle: std::f32::consts::FRAC_PI_4, quality: 3, auto_size: false,
    } }
}

/// Where the source and output sit in layer space.
#[derive(Clone, Copy)]
pub struct Frame { pub src_origin: [i32; 2], pub out_origin: [i32; 2], pub layer: [f32; 2] }

fn hash(x: i32, y: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^ (h >> 15)
}
fn rnd(x: i32, y: i32, s: u32) -> f32 { (hash(x, y, s) >> 8) as f32 / 16_777_216.0 }
fn ease(t: f32) -> f32 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn noise2(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor()); let (u, v) = (ease(x - xi), ease(y - yi));
    let (i, j) = (xi as i32, yi as i32);
    mix(mix(rnd(i, j, s), rnd(i + 1, j, s), u), mix(rnd(i, j + 1, s), rnd(i + 1, j + 1, s), u), v)
}
fn noise(x: f32, y: f32, z: f32, s: u32) -> f32 {
    let zi = z.floor(); let q = |dz: i32| s.wrapping_add((zi as i32 + dz) as u32 ^ 0x5bd1);
    mix(noise2(x, y, q(0)), noise2(x, y, q(1)), ease(z - zi))
}
/// Gradient noise: unlike value noise its slope never vanishes along grid lines, so the
/// swirl built from it does not herd grains into straight rows.
fn slope(x: f32, y: f32, z: f32, s: u32) -> f32 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor()); let (fx, fy, w) = (x - xi, y - yi, ease(z - zi));
    let (i, j, q0, q1) = (xi as i32, yi as i32, s.wrapping_add(zi as i32 as u32 ^ 0x5bd1), s.wrapping_add((zi as i32 + 1) as u32 ^ 0x5bd1));
    let g = |dx: i32, dy: i32| { let dir = |q| { let (sn, cs) = (rnd(i + dx, j + dy, q) * std::f32::consts::TAU).sin_cos(); [cs, sn] };
        let (a, b) = (dir(q0), dir(q1)); mix(a[0], b[0], w) * (fx - dx as f32) + mix(a[1], b[1], w) * (fy - dy as f32) };
    let (u, v) = (ease(fx), ease(fy));
    mix(mix(g(0, 0), g(1, 0), u), mix(g(0, 1), g(1, 1), u), v)
}
/// Smooth noise for the break-up, about -1 to 1. Each layer is turned to its own angle so
/// patches never line up with the pixel grid.
fn torn(x: f32, y: f32, s: u32) -> f32 {
    let (sn, cs) = (0.6 + (s & 15) as f32 * 0.39).sin_cos(); let (x, y) = (x * cs - y * sn, x * sn + y * cs);
    let (xi, yi) = (x.floor(), y.floor()); let (fx, fy) = (x - xi, y - yi); let (i, j) = (xi as i32, yi as i32);
    let g = |dx: i32, dy: i32| { let (sn, cs) = (rnd(i + dx, j + dy, s) * std::f32::consts::TAU).sin_cos(); cs * (fx - dx as f32) + sn * (fy - dy as f32) };
    let (u, v) = (ease(fx), ease(fy));
    1.4 * mix(mix(g(0, 0), g(1, 0), u), mix(g(0, 1), g(1, 1), u), v)
}
/// Divergence-free 2D swirl plus an independent depth wobble.
fn swirl(x: f32, y: f32, t: f32, s: u32, octaves: u32) -> [f32; 3] {
    let e = 0.08;
    let f = |x: f32, y: f32| { let (mut sum, mut amp, mut k) = (0.0, 1.0, 1.0);
        for o in 0..octaves.clamp(1, 5) { sum += amp * 1.3 * slope(x * k, y * k, t, s ^ (o * 9)); amp *= 0.45; k *= 2.2 } sum };
    [(f(x, y + e) - f(x, y - e)) / (2.0 * e), -(f(x + e, y) - f(x - e, y)) / (2.0 * e), noise(x, y, t + 31.0, s) * 2.0 - 1.0]
}

struct Path { pts: Vec<[f32; 2]>, len: Vec<f32> }
impl Path {
    fn new(p: &[[f32; 2]]) -> Option<Self> {
        if p.len() < 2 { return None }
        let mut len = vec![0.0];
        for i in 1..p.len() { len.push(len[i - 1] + (p[i][0] - p[i - 1][0]).hypot(p[i][1] - p[i - 1][1])) }
        (len[p.len() - 1] > 1.0).then(|| Self { pts: p.to_vec(), len })
    }
    fn total(&self) -> f32 { *self.len.last().unwrap() }
    /// (distance along the path, distance away from it)
    fn nearest(&self, q: [f32; 2]) -> (f32, f32) {
        let mut best = (f32::MAX, 0.0);
        for i in 1..self.pts.len() {
            let (a, b) = (self.pts[i - 1], self.pts[i]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l2 = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
            let t = (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0);
            let r = (a[0] + d[0] * t - q[0]).powi(2) + (a[1] + d[1] * t - q[1]).powi(2);
            if r < best.0 { best = (r, self.len[i - 1] + l2.sqrt() * t) }
        }
        (best.1, best.0.sqrt())
    }
    /// Past the end, carries on along the final direction.
    fn at(&self, s: f32) -> [f32; 2] {
        let i = self.len.partition_point(|&l| l < s).clamp(1, self.pts.len() - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let t = (s - self.len[i - 1]) / (self.len[i] - self.len[i - 1]).max(1e-6);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
}

/// Seconds since a grain with release point `t` left (or until it returns, if sooner).
fn real_age(samples: &[(f32, f32)], now: f32, from_start: bool, t: f32) -> Option<f32> {
    let split = samples.partition_point(|s| s.0 <= now + 1e-4).max(1);
    if samples[split - 1].1 < t { return None }
    let cross = |a: (f32, f32), b: (f32, f32)| a.0 + (b.0 - a.0) * ((t - a.1) / (b.1 - a.1)).clamp(0.0, 1.0);
    let up = (1..split).rev().find(|&i| samples[i - 1].1 < t).map(|i| now - cross(samples[i - 1], samples[i]));
    let down = (split..samples.len()).find(|&i| samples[i].1 < t).map(|i| cross(samples[i - 1], samples[i]) - now);
    Some(match (up, down) {
        (Some(u), Some(d)) => u.min(d),
        (None, Some(d)) => d,
        (Some(u), None) => u,
        (None, None) => if from_start { now - samples[0].0 } else { f32::MAX },
    }.max(0.0))
}

/// Notes that the amount falls to `low` some time after the last sample. A layer that starts
/// broken up and gathers later then begins with those grains gone, not just leaving.
pub fn falls_later(samples: &mut Vec<(f32, f32)>, low: f32) {
    let Some(&(t, v)) = samples.last() else { return };
    if samples.iter().all(|s| s.1 > low) { samples.extend([(t + 1e5, v), (t + 1e5 + 1.0, low)]) }
}

const AMOUNT_TAIL: f32 = 0.6;
/// How widely `torn` varies (its standard deviation).
const TORN_SPREAD: f32 = 0.302;
const BINS: usize = 4096;
/// Most moments at which a grain's place is worked out: now, motion blur, trail.
const MOMENTS: usize = 24;

/// Puts edge light on a straight colour. `light` is its brightness-scaled colour, `share` how much of it there is.
fn lit_edge(mode: Blend, c: [f32; 3], light: [f32; 3], color: [f32; 3], share: f32) -> [f32; 3] {
    let share = share.clamp(0.0, 1.0);
    std::array::from_fn(|k| match mode {
        Blend::Add => c[k] + light[k],
        Blend::Screen => c[k] + light[k] * (1.0 - c[k].clamp(0.0, 1.0)),
        Blend::Multiply => c[k] * mix(1.0, color[k], share),
        Blend::Overlay => mix(c[k], if c[k] <= 0.5 { 2.0 * c[k] * color[k] } else { 1.0 - 2.0 * (1.0 - c[k]) * (1.0 - color[k]) }, share),
        _ => mix(c[k], color[k], share),
    })
}

/// A grain waiting to be drawn.
#[derive(Clone, Copy)]
struct Splat {
    /// Pictures: how much of their own colour. Trails: strength at each end.
    mix: [f32; 2],
    x: f32, y: f32, z: f32, ax: [f32; 2], ay: [f32; 2], soft: f32, col: [f32; 4], reach: f32,
    shape: Grain, blend: Blend, id: u32, tex: Option<([f32; 2], [f32; 4])>, contact: bool,
}
/// One released grain, before it is moved.
/// `kind` is 0 for grains, 1 for fine dust, 2 for embers.
struct Seed { home: [f32; 2], c: [f32; 4], r: [f32; 4], id: u32, secs: f32, age: f32, kind: u32 }

pub fn render(src: &Image, sprite: Option<&Image>, paths: &[Vec<[f32; 2]>], clock: &Clock, s: &Settings, fr: Frame, ow: usize, oh: usize) -> Image {
    render_with(false, src, Pics { grain: sprite, dust: sprite, back: None }, paths, clock, s, fr, ow, oh)
}
/// `card` draws on the graphics card when there is a suitable one, else on the processor.
pub fn render_with(card: bool, src: &Image, pics: Pics, paths: &[Vec<[f32; 2]>], clock: &Clock, s: &Settings, fr: Frame, ow: usize, oh: usize) -> Image {
    let back = pics.back.filter(|b| b.w == ow && b.h == oh);
    let mut out = match back { Some(b) => b.clone(), None => Image::new(ow, oh) };
    if src.w == 0 || src.h == 0 || ow == 0 || oh == 0 { return out }
    let mut set = s.clone();
    if s.auto_size { let k = fr.layer[0].hypot(fr.layer[1]) / 2203.0; set.cell *= k; set.dust_size *= k; set.ember_size *= k }
    if s.quality < 2 { let k = [0.4, 0.7][s.quality as usize]; set.dust *= k; set.ember *= k }
    if s.order == Order::Inward { set.blast = -s.blast }
    let s = &set;
    let (sx, sy) = (fr.src_origin[0] as f32, fr.src_origin[1] as f32);
    let amount = match clock {
        Clock::Amount(a) => a.clamp(0.0, 1.0) * (1.0 + AMOUNT_TAIL),
        Clock::Real { samples, now, .. } => samples.get(samples.partition_point(|v| v.0 <= *now + 1e-4).max(1) - 1).map_or(0.0, |v| v.1).clamp(0.0, 1.0),
    };
    let pixel = |x: usize, y: usize| -> Option<usize> {
        let ix = x as i32 + fr.out_origin[0] - fr.src_origin[0]; let iy = y as i32 + fr.out_origin[1] - fr.src_origin[1];
        (ix >= 0 && iy >= 0 && ix < src.w as i32 && iy < src.h as i32).then(|| iy as usize * src.w + ix as usize)
    };
    if amount <= 0.0 {
        if !s.grains_only && !s.rim_only {
            out.px.par_chunks_mut(ow).enumerate().for_each(|(y, row)| for (x, o) in row.iter_mut().enumerate() { if let Some(i) = pixel(x, y) { let p = src.px[i]; for k in 0..4 { o[k] = o[k] * (1.0 - p[3] * s.master) + p[k] * s.master } } });
        }
        return out
    }

    // Rounding must not leave a trace at exactly 100%.
    if matches!(clock, Clock::Amount(a) if *a >= 1.0) { return out }
    let mut lines: Vec<Path> = if s.path_in_turn { Path::new(&paths.concat()).into_iter().collect() } else { paths.iter().filter_map(|p| Path::new(p)).collect() };
    lines.truncate(2);
    let line_for = |p: [f32; 2]| -> Option<&Path> {
        if lines.len() < 2 { return lines.first() }
        let far = |l: &Path| if s.path_from_start { (l.pts[0][0] - p[0]).hypot(l.pts[0][1] - p[1]) } else { l.nearest(p).1 };
        Some(if far(&lines[0]) <= far(&lines[1]) { &lines[0] } else { &lines[1] })
    };

    // The break-up order: every point of the layer gets a place in the queue, 0 to 1.
    let (dx, dy) = (s.angle.cos(), s.angle.sin());
    let half = (fr.layer[0] * dx.abs() + fr.layer[1] * dy.abs()).max(1.0) * 0.5;
    let mid = [fr.layer[0] * 0.5, fr.layer[1] * 0.5];
    let far = [[0.0, 0.0], [fr.layer[0], 0.0], [0.0, fr.layer[1]], fr.layer].iter()
        .map(|c| (c[0] - s.center[0]).hypot(c[1] - s.center[1])).fold(1.0, f32::max);
    let rag = if s.order == Order::Patches { 1.0 } else { s.raggedness.clamp(0.0, 1.0) };
    let clump = s.clump.max(1.0); let det = s.detail.clamp(0.0, 1.0);
    let field = |p: [f32; 2], c: &[f32; 4]| -> f32 {
        let rough = if rag > 0.0 || s.explode {
            let (x, y) = (p[0] / clump, p[1] / clump);
            let (x, y) = (x * 0.75, y * 0.75);
            let n = torn(x, y, s.seed) + det * (0.5 * torn(x * 2.1, y * 2.1, s.seed ^ 77) + 0.27 * torn(x * 4.7, y * 4.7, s.seed ^ 191) + 0.16 * torn(x * 11.0, y * 11.0, s.seed ^ 403));
            // Finer detail averages out toward the middle; undo that so every detail level breaks up at the same pace.
            (n / (TORN_SPREAD * (1.0 + det * det * 0.35).sqrt()) * 0.23 + 0.51).clamp(0.0, 1.0)
        } else { 0.5 };
        if s.explode { return rough * 0.05 }
        let base = match s.order {
            Order::Sweep => ((p[0] - mid[0]) * dx + (p[1] - mid[1]) * dy) / (2.0 * half) + 0.5,
            Order::Radial => (p[0] - s.center[0]).hypot(p[1] - s.center[1]) / far,
            Order::Inward => 1.0 - (p[0] - s.center[0]).hypot(p[1] - s.center[1]) / far,
            Order::Scattered => rnd((p[0] / s.cell.max(1.0)).floor() as i32, (p[1] / s.cell.max(1.0)).floor() as i32, s.seed ^ 5),
            Order::Brightness => 1.0 - (c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722) / c[3].max(1e-4),
            Order::AlongPath => line_for(p).map_or(0.5, |q| q.nearest(p).0 / q.total()),
            Order::Patches => 0.0,
        }.clamp(0.0, 1.0);
        (base * (1.0 - rag) + rough * rag).clamp(0.0, 1.0)
    };
    let soft = s.soft.max(0.002);
    // `front` runs from -soft to 1, so 0% is untouched and 100% is fully eaten away.
    let front = if amount >= 1.0 { 1.0 } else { amount * (1.0 + soft) - soft };
    let release = |f: f32| (f + soft * 0.5) / (1.0 + soft);

    // Ages by release point, looked up rather than recomputed for every grain.
    let life = s.life.max(0.02);
    let ages: Vec<f32> = match clock {
        Clock::Amount(_) => vec![],
        Clock::Real { samples, now, from_start } => (0..=BINS).into_par_iter().map(|i| real_age(samples, *now, *from_start, (i as f32 / BINS as f32).max(1e-5)).unwrap_or(-1.0)).collect(),
    };
    let secs_at = |t: f32| -> f32 {
        if ages.is_empty() { (amount - t) / AMOUNT_TAIL * life } else { ages[(t.clamp(0.0, 1.0) * BINS as f32).ceil() as usize] }
    };

    let cell = s.cell.max(1.0);
    let (gx0, gy0) = ((sx / cell).floor() as i32, (sy / cell).floor() as i32);
    let gw = (((sx + src.w as f32) / cell).ceil() as i32 - gx0).max(1);
    let gh = (((sy + src.h as f32) / cell).ceil() as i32 - gy0).max(1);
    let longest = life * s.dust_life.max(1.0).max(if s.ember > 0.0 { s.ember_life } else { 0.0 }).max(if s.stray > 0.0 { s.stray_life } else { 0.0 });
    let seeds: Vec<Seed> = (0..gh).into_par_iter().flat_map_iter(|j| {
        let mut list = Vec::new();
        for i in 0..gw {
            let (cx, cy) = (gx0 + i, gy0 + j);
            let span = |c: i32, o: f32, n: usize| (((c as f32 * cell - o).ceil().max(0.0) as usize).min(n), (((c + 1) as f32 * cell - o).ceil().max(0.0) as usize).min(n));
            let ((x0, x1), (y0, y1)) = (span(cx, sx, src.w), span(cy, sy, src.h));
            let mut c = [0.0f32; 4]; let mut n = 0.0;
            for y in y0..y1 { for p in &src.px[y * src.w + x0..y * src.w + x1] { for k in 0..4 { c[k] += p[k] } n += 1.0 } }
            if n <= 0.0 || c[3] <= 0.004 * n { continue }
            for k in &mut c { *k /= n }
            let p = [(cx as f32 + 0.5) * cell, (cy as f32 + 0.5) * cell];
            let t = release(field(p, &c));
            // Dust works loose while the layer around it is still softening, so it runs ahead of the edge.
            let lead = soft * 1.3;
            let secs = secs_at(t);
            // Stray specks go earlier still, so a few show in front of the edge.
            let early = if s.stray > 0.0 { lead + 0.02 } else { lead };
            if secs_at(t - early) < 0.0 || secs > longest { continue }
            let mut push = |home: [f32; 2], key: u32, secs: f32, kind: u32| {
                if secs < 0.0 { return }
                let r: [f32; 4] = std::array::from_fn(|k| rnd(cx, cy, key.wrapping_add(1000 + k as u32 * 97)));
                let long = [1.0, s.dust_life, s.ember_life, s.stray_life][kind as usize]; let long = if ages.is_empty() { long.min(1.0) } else { long };
                let vary = if kind == 0 { s.life_vary } else { s.dust_life_vary };
                let l = life * long.max(0.02) * (1.0 - vary.clamp(0.0, 0.95) * rnd(cx, cy, key ^ 0x51f));
                let age = secs / l;
                if age < 1.0 { list.push(Seed { home, c, r, id: hash(cx, cy, key ^ 0xabc), secs, age, kind }) }
            };
            if rnd(cx, cy, s.seed ^ 61) < s.density { push(p, s.seed, secs, 0) }
            for (kind, want, salt, step) in [(1, s.dust.max(0.0), 733, 7919), (2, s.ember.max(0.0), 1871, 104_729), (3, s.stray.max(0.0), 2903, 15_485_863)] {
                let count = want as u32 + u32::from(rnd(cx, cy, s.seed ^ salt) < want.fract());
                for m in 0..count {
                    let key = s.seed.wrapping_add(step * (m + 1));
                    let home = [(cx as f32 + rnd(cx, cy, key ^ 3)) * cell, (cy as f32 + rnd(cx, cy, key ^ 4)) * cell];
                    push(home, key, secs_at(t - if kind == 3 { early } else { lead } * rnd(cx, cy, key ^ 8)) - rnd(cx, cy, key ^ 6) * 0.12f32.min([0.0, s.dust_life, s.ember_life, 0.0][kind as usize]) * life * f32::from(!ages.is_empty()), kind);
                }
            }
        }
        list
    }).collect();

    // Where a grain is `a` seconds after leaving home.
    let place = |g: &Seed, a: f32| -> [f32; 3] {
        let (p, r) = (g.home, &g.r);
        let a = if s.cling > 0.0 && a > 0.0 { a * a / (a + s.cling * (0.4 + 1.2 * r[3])) } else { a };
        let k = s.drag.max(0.0);
        let e = if k > 1e-3 { (1.0 - (-k * a).exp()) / k } else { a };
        let th = r[0] * std::f32::consts::TAU; let up = r[1] * 2.0 - 1.0; let fl = (1.0 - up * up).max(0.0).sqrt();
        let loose = [1.0, 1.5, 1.9, 1.9 * s.stray_spread][g.kind as usize]; let light = g.kind > 0;
        let kick = s.burst * (0.35 + r[2]) * loose; let gust = if g.kind == 3 { 0.7 * r[3] } else if light { 0.55 + 1.0 * r[3] } else { 0.7 + 0.6 * r[3] };
        let mut q = [p[0] + (s.wind[0] * gust + th.cos() * fl * kick) * e,
                     p[1] + (s.wind[1] * gust + th.sin() * fl * kick) * e + 0.5 * s.gravity * a * a,
                     (s.wind[2] * gust + up * kick) * e];
        // A ring opening from the centre also pushes its pieces outward, more gently than a blast.
        if s.explode || s.order == Order::Radial || s.order == Order::Inward {
            let d = [p[0] - s.center[0], p[1] - s.center[1]]; let l = d[0].hypot(d[1]).max(1.0);
            // Mostly even, so the blast carries the layer's shape outward instead of smearing it.
            let v = s.blast * if s.explode { 1.0 } else { 0.3 } * (0.78 + 0.35 * r[2] * r[2] + 0.18 * r[3]) * if light { 1.1 } else { 1.0 };
            let (cs, sn) = ((th.cos() * 0.2 + d[0] / l), (th.sin() * 0.2 + d[1] / l));
            // Pulled inward, pieces slow as they gather at the centre rather than shooting through it.
            let go = if v < 0.0 { -l * (1.0 - (v * e / l).exp()) } else { v * e };
            q[0] += cs * go; q[1] += sn * go; q[2] += up * go * 0.4;
        }
        let settle = 1.0 - (-2.5 * a).exp();
        if s.path_pull > 0.0 { if let Some(t) = line_for(p) {
            let run = s.path_speed * gust * a * a / (a + 0.25);
            let off = [th.cos() * r[2].sqrt() * s.path_spread * settle, th.sin() * r[2].sqrt() * s.path_spread * settle];
            let on = if s.path_from_start {
                let st = t.pts[0]; let d = (p[0] - st[0]).hypot(p[1] - st[1]).max(1.0);
                if run < d { let f = run / d; [mix(p[0], st[0], f), mix(p[1], st[1], f)] } else { t.at(run - d) }
            } else {
                let u = t.nearest(p).0; let (o, st) = (t.at(u + run), t.at(u)); let keep = 1.0 / (1.0 + 2.5 * a);
                [o[0] + (p[0] - st[0]) * keep, o[1] + (p[1] - st[1]) * keep]
            };
            let w = s.path_pull.min(1.0); let mut off = off;
            if s.path_curve != 0.0 || s.path_twist != 0.0 {
                let along = run / s.path_wave.max(1.0) * std::f32::consts::TAU;
                let side = { let u = t.nearest(on).0; let (a, b) = (t.at(u - 2.0), t.at(u + 2.0)); let d = [b[0] - a[0], b[1] - a[1]]; let l = d[0].hypot(d[1]).max(1e-4); [-d[1] / l, d[0] / l] };
                if s.path_twist != 0.0 {
                    // Wind around the path like a rope.
                    let (sn, cs) = (th + along * s.path_twist).sin_cos(); let far = r[2].sqrt() * s.path_spread * settle;
                    off = [side[0] * cs * far, side[1] * cs * far]; q[2] += sn * far * w;
                }
                let sway = (along + r[1] * 1.2).sin() * s.path_curve * settle;
                off[0] += side[0] * sway; off[1] += side[1] * sway;
            }
            q[0] = mix(q[0], on[0] + off[0], w); q[1] = mix(q[1], on[1] + off[1], w);
        } }
        q[2] += (r[1] - 0.5) * s.depth * settle;
        if s.swirl != 0.0 {
            let sc = s.swirl_scale.max(1.0);
            let f = swirl(q[0] / sc, q[1] / sc, (s.time + a * 0.3) * s.swirl_rate, s.seed ^ 303, 2);
            for i in 0..3 { q[i] += f[i] * s.swirl * e * loose }
        }
        if s.wave != 0.0 {
            let w = wave_at(s, &q); let f = swirl(w[0], w[1], w[2], s.seed ^ 911, s.wave_detail);
            for i in 0..3 { q[i] += f[i] * s.wave * settle }
        }
        q
    };
    let lens = s.lens.max(1.0);
    let project = |q: [f32; 3]| -> Option<[f32; 3]> {
        if !s.three_d { return Some([q[0], q[1], 1.0]) }
        let d = lens - q[2]; // +z comes toward the viewer
        if d < lens * 0.05 { return None }
        let k = lens / d; Some([mid[0] + (q[0] - mid[0]) * k, mid[1] + (q[1] - mid[1]) * k, k])
    };

    // The card can work out the drifting, which is most of the effort when there are many grains.
    let guide: Vec<f32> = if card { lines.iter().flat_map(|l| l.pts.iter().zip(&l.len).flat_map(|(p, d)| [p[0], p[1], *d])).collect() } else { vec![] };
    let (n0, n1) = (lines.first().map_or(0, |l| l.pts.len()) as u32, lines.get(1).map_or(0, |l| l.pts.len()) as u32);
    // The moments needed, as seconds before now: now itself, then motion blur, then the trail.
    let blur_time = 2.0 * s.streak * s.shutter / 360.0 * s.frame * 0.5;
    let blurs = if blur_time > 0.0 { s.blur_steps.clamp(1, 6) as usize } else { 0 };
    let tails = if s.trail > 0.0 && s.trail_len > 0.0 { [5, 8, 12, 16][s.quality.min(3) as usize].min(3_000_000 / seeds.len().max(1)).max(2) } else { 0 };
    let mut ago = vec![0.0f32]; ago.extend((1..=blurs).map(|i| blur_time * i as f32 / blurs as f32)); ago.extend((1..=tails).map(|i| s.trail_len * i as f32 / tails as f32));
    let each = 3 * ago.len();
    let moved = if card {
        let flags = u32::from(s.explode) | u32::from(matches!(s.order, Order::Radial | Order::Inward)) << 1 | u32::from(s.path_from_start) << 4;
        let w = |i: usize| -> [f32; 4] { std::array::from_fn(|k| ago.get(i * 4 + k).copied().unwrap_or(0.0)) };
        debug_assert!(ago.len() <= MOMENTS);
        gpu::drift(&([[s.time, s.drag.max(0.0), s.burst, s.gravity], [s.wind[0], s.wind[1], s.wind[2], s.depth], [s.center[0], s.center[1], s.blast, s.swirl],
            [s.swirl_scale.max(1.0), s.swirl_rate, s.wave, s.wave_scale.max(1.0)], [s.wave_rate, s.wave_drift * s.time, s.path_pull, s.path_speed], [s.path_spread, s.path_curve, s.path_twist, s.path_wave.max(1.0)], w(0), w(1), w(2), w(3), w(4), w(5)],
            [[s.seed, s.wave_detail, s.cling.max(0.0).to_bits(), 0], [seeds.len() as u32, ago.len() as u32, 0, 0], [flags, s.stray_spread.to_bits(), 0, 0], [n0, n1, 0, 0]]), &guide, &seeds, each)
    } else { None };
    let spot = |i: usize, g: &Seed, m: usize| match &moved { Some(v) => { let i = i * each + m * 3; [v[i], v[i + 1], v[i + 2]] } None => place(g, (g.secs - ago[m]).max(0.0)) };

    let mut splats: Vec<Splat> = seeds.par_iter().enumerate().flat_map_iter(|(i, g)| {
        let (age, r, light) = (g.age, &g.r, g.kind > 0);
        let mut pieces: Vec<Splat> = Vec::new();
        let make = |pieces: &mut Vec<Splat>| -> Option<Splat> {
            let q = spot(i, g, 0); let v = project(q)?;
            let shape = [s.grain, s.dust_grain, Grain::Disc, s.dust_grain][g.kind as usize];
            let pick = |a: f32, b: f32| if light { b } else { a };
            let (size_vary, shrink, tumble) = (pick(s.size_vary, s.dust_size_vary), pick(s.shrink, s.dust_shrink), pick(s.tumble, s.dust_tumble));
            let (fade_in, fade, glitter, rate) = (pick(s.fade_in, s.dust_fade_in), pick(s.fade, s.dust_fade), pick(s.glitter, s.dust_glitter), pick(s.glitter_rate, s.dust_glitter_rate));
            let grow = (g.secs * 8.0).min(1.0);
            // Mostly small pieces with a few large ones.
            let vary = 1.0 + (0.25 + 2.6 * r[2].powi(5) - 1.0) * size_vary.clamp(0.0, 1.0) * grow;
            let base = match g.kind { 0 => cell * mix(1.0, s.size, grow), 1 => s.dust_size, 3 => s.dust_size * s.stray_size, _ => s.ember_size };
            let mut rad = 0.5 * base * vary * (1.0 - shrink * age) * v[2] * if shape == Grain::Sprite { pick(s.pic_size, s.dust_pic_size) } else { 1.0 };
            let (mut m, mut n) = (1.0, 0.5);
            if s.wave_size != 0.0 || s.wave_fade != 0.0 {
                let w = wave_at(s, &q); n = noise(w[0] * 1.7, w[1] * 1.7, w[2], s.seed ^ 77);
                rad *= (1.0 + s.wave_size * (n * 2.0 - 1.0) * 1.8 * grow).max(0.05);
            }
            m *= 1.0 - (s.wave_fade * n * grow).clamp(0.0, 1.0);
            if rad < 0.02 { return None }
            let blur = if s.three_d { ((q[2] - s.focus).abs() / lens * s.defocus * v[2]).min(160.0) } else { 0.0 };
            let spin = tumble * g.secs * 3.0 * (r[3] * 2.0 - 1.0) + if shape == Grain::Pixel { 0.0 } else { r[0] * 6.28 * grow };
            let (sn, cs) = spin.sin_cos();
            let (mut ax, mut ay, mut lit) = ([cs * rad, sn * rad], [-sn * rad, cs * rad], 1.0);
            // Stray specks are slightly long, and settle to their own brightness as they leave the layer.
            if g.kind == 3 && shape == Grain::Disc { ax = ax.map(|v| v * 1.35); ay = ay.map(|v| v * 0.75) }
            if shape == Grain::Line { ax = ax.map(|v| v * 1.25); ay = ay.map(|v| v * 0.18) }
            if s.three_d && tumble > 0.0 && !matches!(shape, Grain::Disc | Grain::Mist | Grain::Lens) {
                let turn = |k: usize| (tumble * g.secs * 3.5 * (r[k] - 0.5) * 2.0).cos().abs().max(0.15);
                let (fa, fb) = (turn(0), if shape == Grain::Line { 1.0 } else { turn(1) });
                for k in 0..2 { ax[k] *= fa; ay[k] *= fb }
                lit = 0.6 + 0.4 * fa * fb;
            }
            // Where the grain was over the time the shutter is open, on screen.
            let mut line = [[v[0], v[1]]; 7]; let mut joints = 0; let mut long = 0.0;
            for k in 1..=blurs { let Some(b) = project(spot(i, g, k)) else { break }; line[k] = [b[0], b[1]]; long += (line[k][0] - line[k - 1][0]).hypot(line[k][1] - line[k - 1][1]); joints = k }
            let streaked = joints > 0 && long * 0.5 > 0.25;
            // Steps shorter than the grain itself would show as ridges, so take fewer.
            let want = ((long / rad.max(2.0)) as usize).clamp(1, joints.max(1));
            if want < joints { for k in 1..=want { line[k] = line[(k * joints + want / 2) / want] } joints = want }
            if streaked { m *= (rad / (long * 0.5 + rad)).powf(0.6) }
            let area = if streaked { 4.0 * (long * 0.5 + rad) * rad } else { 4.0 * (ax[0] * ay[1] - ax[1] * ay[0]).abs() };
            if blur > 0.3 { m *= (area.max(0.5) / (area.sqrt() + 1.6 * blur).powi(2)).clamp(0.01, 1.0) }
            if fade > 0.0 {
                let x = ((1.0 - age) / fade.min(1.0)).clamp(0.0, 1.0);
                let x = if s.fade_curve == 0.5 { x } else { x.powf(2f32.powf((0.5 - s.fade_curve) * 4.0)) };
                m *= mix(x, x * x * (3.0 - 2.0 * x), s.fade_ease);
            }
            if fade_in > 0.0 { m *= (age / (fade_in * 0.5)).clamp(0.0, 1.0) }
            if glitter > 0.0 {
                let w = noise2((s.time * rate) + r[0] * 97.0, r[1] * 51.0, g.id);
                m *= 1.0 - glitter.min(1.0) * (1.0 - ((w - 0.45) * 5.0).clamp(0.0, 1.0));
            }
            m *= pick(s.opacity, s.dust_opacity).clamp(0.0, 1.0) * (1.0 - pick(s.opacity_vary, s.dust_opacity_vary).clamp(0.0, 1.0) * (g.id & 0xffff) as f32 / 65536.0);
            if g.kind == 3 { m *= s.stray_opacity.clamp(0.0, 1.0) }
            if m <= 0.003 { return None }
            let (tone, share, gain, blend) = match g.kind { 0 => (s.tint, s.tint_mix, 1.0, s.blend), 1 | 3 => (s.dust_color, s.dust_mix, s.dust_glow * if g.kind == 3 { mix(1.0, s.stray_glow, (age * 2.5).min(1.0)) } else { 1.0 }, s.dust_blend), _ => (s.ember_color, s.ember_mix, s.ember_glow, s.ember_blend) };
            let heat = s.rim * 0.8 * (1.0 - g.secs / 0.35).max(0.0).powi(2);
            let mut col = [0.0; 4];
            for k in 0..3 { col[k] = mix(g.c[k], tone[k] * g.c[3], share.clamp(0.0, 1.0)) * lit * gain }
            if heat > 0.0 { let hot = lit_edge(if light { s.dust_rim_blend } else { s.grain_rim_blend }, std::array::from_fn(|k| col[k] / g.c[3]), s.rim_color.map(|v| v * heat), s.rim_color, heat); for k in 0..3 { col[k] = hot[k] * g.c[3] } }
            col[3] = g.c[3];
            let col = col.map(|v| v * m);
            if s.rim_only { return None }
            let at = |x: f32, y: f32| (x - fr.out_origin[0] as f32, y - fr.out_origin[1] as f32);
            // The trail: tapering, fading pieces along the way it came, painted under the grain.
            if tails > 0 {
                let mut a = [v[0], v[1]]; let thick = if shape == Grain::Line { rad * 0.25 } else { rad * 0.8 };
                for k in 0..tails {
                    if g.secs <= ago[1 + blurs + k] - s.trail_len / tails as f32 { break }
                    let Some(b) = project(spot(i, g, 1 + blurs + k)) else { break };
                    let d = [(a[0] - b[0]) * 0.5, (a[1] - b[1]) * 0.5]; let l = d[0].hypot(d[1]);
                    if l > 0.05 {
                        let (t0, t1) = (1.0 - k as f32 / tails as f32, 1.0 - (k + 1) as f32 / tails as f32); let w = (thick * (0.25 + 0.75 * t0)).max(0.05);
                        let (x, y) = at((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5); let f = s.trail.min(1.0) * 0.75;
                        pieces.push(Splat { mix: [t1 * t1, t0 * t0], x, y, z: q[2] - 0.002, ax: d, ay: [-d[1] / l * w, d[0] / l * w], soft: blur, col: col.map(|v| v * f), reach: l + w + blur * 2.0 + 1.5,
                            shape: Grain::Trail, blend, id: g.id, tex: None, contact: false });
                    }
                    a = [b[0], b[1]];
                }
            }
            let tex = (shape == Grain::Chunk && !light && cell >= 4.0 && share < 0.99).then_some((g.home, g.c));
            let (x, y) = at(v[0], v[1]);
            // Stray specks stay behind everything else, so they never speckle the solid edge.
            let one = Splat { mix: [pick(s.pic_mix, s.dust_pic_mix).clamp(0.0, 1.0), if light { 1.0 } else { 0.0 }], x, y, z: if g.kind == 3 { q[2] - 1e5 } else { q[2] }, ax, ay, soft: blur, col, reach: 0.0, shape, blend, id: g.id, tex, contact: false };
            let reach = |p: &Splat| (p.ax[0].hypot(p.ax[1]) + p.ay[0].hypot(p.ay[1])) + blur * 2.0 + 1.5;
            if !streaked { return Some(Splat { reach: reach(&one), ..one }) }
            // Motion blur stretches the grain along the way it came, bending with it when there are several steps.
            // Steps meet end to end, rising at the front and dying away at the back.
            let mut last = None; let fade = |k: usize| ((k.min(joints - k)) as f32 / (joints as f32 * 0.35)).min(1.0);
            for k in 1..=joints {
                let (a, b) = (line[k - 1], line[k]); let d = [(a[0] - b[0]) * 0.5, (a[1] - b[1]) * 0.5]; let l = d[0].hypot(d[1]).max(1e-4);
                let p = if joints == 1 { let f = (l + rad) / l; Splat { ax: [d[0] * f, d[1] * f], ay: [-d[1] / l * rad, d[0] / l * rad], soft: if blurs > 1 { blur.max(rad * 0.35) } else { blur }, ..one } } else {
                    // Outer ends reach on by the grain's own size.
                    let (front, rear) = (if k == 1 { rad } else { 0.0 }, if k == joints { rad } else { 0.0 }); let f = (l + (front + rear) * 0.5) / l; let slide = (front - rear) * 0.5 / l;
                    let (x, y) = at((a[0] + b[0]) * 0.5 + d[0] * slide, (a[1] + b[1]) * 0.5 + d[1] * slide);
                    Splat { x, y, ax: [d[0] * f, d[1] * f], ay: [-d[1] / l * rad, d[0] / l * rad], mix: [fade(k), fade(k - 1)], soft: blur.max(rad * 0.35), shape: Grain::Trail, tex: None, ..one }
                };
                let p = Splat { reach: reach(&p), ..p };
                if let Some(o) = last.replace(p) { pieces.push(o) }
            }
            last
        };
        let main = make(&mut pieces);
        let shade = main.as_ref().filter(|_| s.shadow > 0.0 && !light).map(|p| {
            let a = (p.col[3] * s.shadow).min(1.0); let c = s.shadow_color;
            Splat { x: p.x + s.shadow_dist * s.shadow_angle.cos(), y: p.y + s.shadow_dist * s.shadow_angle.sin(), z: p.z - 0.01, soft: p.soft + s.shadow_soft, reach: p.reach + s.shadow_soft * 2.0,
                col: [c[0] * a, c[1] * a, c[2] * a, a], shape: Grain::Disc, blend: Blend::Normal, tex: None, contact: s.shadow_on_grains, ..*p }
        });
        let press = |p: &Splat, amount: f32, size: f32, dist: f32, angle: f32| {
            let grow = |v: [f32; 2]| { let l = v[0].hypot(v[1]).max(1e-4); let f = (l + size) / l; [v[0] * f, v[1] * f] };
            let (ax, ay) = (grow(p.ax), grow(p.ay));
            Splat { x: p.x + dist * angle.cos(), y: p.y + dist * angle.sin(), z: p.z - 0.005, ax, ay, reach: ax[0].hypot(ax[1]) * 1.5 + ay[0].hypot(ay[1]) * 1.5 + p.soft * 2.0 + 1.5,
                col: [0.0, 0.0, 0.0, (p.col[3] * amount).min(1.0)], shape: Grain::Mist, blend: Blend::Normal, tex: None, contact: true, ..*p }
        };
        let touch = main.as_ref().filter(|_| s.contact > 0.0 && !light).map(|p| press(p, s.contact * 0.45, s.contact_size, 0.0, 0.0));
        let nook = main.as_ref().filter(|_| s.nook > 0.0 && !light).map(|p| press(p, s.nook * 0.4, s.nook_size, s.nook_dist, s.nook_angle));
        let core = main.as_ref().filter(|_| s.core > 0.0 && !light).map(|p| { let f = s.core_size.max(0.01);
            Splat { z: p.z + 0.001, ax: p.ax.map(|v| v * f), ay: p.ay.map(|v| v * f), col: [0.0, 0.0, 0.0, (p.col[3] * s.core * 0.45).min(1.0)], shape: Grain::Mist, blend: Blend::Normal, tex: None, contact: true, ..*p } });
        shade.into_iter().chain(touch).chain(nook).chain(pieces).chain(main).chain(core)
    }).filter(|p| p.x + p.reach > 0.0 && p.y + p.reach > 0.0 && p.x - p.reach < ow as f32 && p.y - p.reach < oh as f32).collect();
    if s.three_d {
        // Sort light keys, then move each grain once.
        let mut keys: Vec<(f32, u32)> = splats.par_iter().enumerate().map(|(i, p)| (p.z, i as u32)).collect();
        keys.par_sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        splats = keys.par_iter().map(|k| splats[k.1 as usize]).collect();
    }

    let warm = (amount * 25.0).min(1.0);
    let hot: [f32; 3] = std::array::from_fn(|k| s.rim_color[k].max(0.0).sqrt());
    let width = s.rim_width.max(1e-3);
    if card {
        let order = [Order::Sweep, Order::Radial, Order::Patches, Order::Scattered, Order::Brightness, Order::AlongPath, Order::Inward].iter().position(|o| *o == s.order).unwrap() as u32;
        let flags = u32::from(s.explode) | u32::from(s.rim_only) << 1 | u32::from(s.grains_only) << 2 | u32::from(!ages.is_empty()) << 3 | u32::from(s.path_from_start) << 4 | u32::from(back.is_some()) << 5;
        let size = |i: Option<&Image>| i.map_or((0, 0), |p| (p.w as u32, p.h as u32)); let (pic, pic2) = (size(pics.grain), size(pics.dust));
        let job = gpu::Job {
            f: [[amount, front, soft, warm], [mid[0], mid[1], dx, dy], [half, far, rag, clump], [det, cell, life, s.afterglow],
                [s.center[0], s.center[1], s.rim, width], [s.rim_color[0], s.rim_color[1], s.rim_color[2], s.char],
                [hot[0], hot[1], hot[2], 0.23 / (TORN_SPREAD * (1.0 + det * det * 0.35).sqrt())],
                [sx, sy, fr.out_origin[0] as f32, fr.out_origin[1] as f32], [s.master, s.round.clamp(0.0, 1.0), 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]],
            u: [[ow as u32, oh as u32, src.w as u32, src.h as u32], [pic.0, pic.1, s.seed, order], [flags, ow.div_ceil(16) as u32, 0, BLENDS.iter().position(|b| *b == s.rim_blend).unwrap() as u32], [n0, n1, pic2.0, pic2.1]],
            ages: &ages, path: guide, src, pics: Pics { back, ..pics }, ow, oh,
        };
        if let Some(done) = gpu::paint(&job, &splats) { return done }
    }

    if !s.grains_only {
        out.px.par_chunks_mut(ow).enumerate().for_each(|(y, row)| for (x, o) in row.iter_mut().enumerate() {
            let Some(i) = pixel(x, y) else { continue };
            let mut p = src.px[i];
            if p[3] <= 0.0 { continue }
            let at = [(x as i32 + fr.out_origin[0]) as f32 + 0.5, (y as i32 + fr.out_origin[1]) as f32 + 0.5];
            let f = field(at, &p); let d = f - front;
            // Embers left hanging where the layer has just gone.
            let ember = if s.afterglow > 0.0 && s.rim > 0.0 && d < soft {
                let t = secs_at(release(f));
                if t > 0.0 && t < s.afterglow {
                    let left = 1.0 - t / s.afterglow; let n = 0.5 + 0.75 * torn(at[0] / clump * 4.0, at[1] / clump * 4.0, s.seed ^ 515) + 0.3 * torn(at[0] / clump * 11.0, at[1] / clump * 11.0, s.seed ^ 519);
                    (t * 40.0).min(1.0) * left * left * (n * 2.2 - 0.35 * (2.0 - left)).clamp(0.0, 1.0) * s.rim.min(1.5) * p[3]
                } else { 0.0 }
            } else { 0.0 };
            if ember > 0.0 {
                let c: [f32; 3] = std::array::from_fn(|k| s.rim_color[k] * ember * 0.7 + hot[k] * ember.powi(3) * 0.4);
                let a = c[0].max(c[1]).max(c[2]).min(1.0);
                for k in 0..3 { o[k] = o[k] * (1.0 - a) + c[k] } o[3] += a * (1.0 - o[3]);
            }
            if d <= 0.0 { continue }
            let g = (1.0 - d / width).clamp(0.0, 1.0) * warm;
            if s.char > 0.0 { let b = (1.0 - d / (width * 2.2)).clamp(0.0, 1.0) * warm; for k in 0..3 { p[k] *= 1.0 - s.char.min(1.0) * b } }
            if s.rim_only { let a = p[3] * (g * 1.6).min(1.0); for k in 0..3 { p[k] = 0.0 } p[3] = a }
            if s.rim > 0.0 && g > 0.0 && p[3] > 0.0 {
                let c = lit_edge(s.rim_blend, std::array::from_fn(|k| p[k] / p[3]), std::array::from_fn(|k| (s.rim_color[k] * g * g + hot[k] * g.powi(6)) * s.rim), s.rim_color, g * s.rim);
                for k in 0..3 { p[k] = c[k] * p[3] }
            }
            let cov = (d / soft).min(1.0);
            let a = p[3] * cov;
            for k in 0..4 { o[k] = o[k] * (1.0 - a) + p[k] * cov }
            if s.rim > 0.0 && (g > 0.0 || ember > 0.0) { o[3] = o[3].max(o[0].max(o[1]).max(o[2]).min(1.0)) }
        });
    }

    // Paint in horizontal bands so threads never share a row.
    let bh = 16usize; let round = s.round.clamp(0.0, 1.0); let nb = oh.div_ceil(bh);
    let mut bins: Vec<Vec<u32>> = vec![Vec::new(); nb];
    for (i, p) in splats.iter().enumerate() {
        let a = ((p.y - p.reach).max(0.0) as usize) / bh; let b = (((p.y + p.reach).max(0.0) as usize) / bh).min(nb - 1);
        for bin in &mut bins[a..=b] { bin.push(i as u32) }
    }
    out.px.par_chunks_mut(ow * bh).zip(bins.par_iter()).enumerate().for_each(|(b, (band, list))| {
        let top = b * bh; let rows = band.len() / ow;
        for &i in list {
            let p = &splats[i as usize];
            // Grains thinner than a pixel are widened and dimmed, so they never flicker out.
            let (la, lb) = (p.ax[0].hypot(p.ax[1]).max(1e-4), p.ay[0].hypot(p.ay[1]).max(1e-4));
            let (ea, eb) = (la.max(0.5) + p.soft, lb.max(0.5) + p.soft);
            let thin = (la / la.max(0.5)) * (lb / lb.max(0.5));
            let ua = [p.ax[0] / la, p.ax[1] / la]; let ub = [p.ay[0] / lb, p.ay[1] / lb];
            let edge = 0.5 + p.soft;
            let bright = matches!(p.blend, Blend::Add | Blend::Screen) || p.col[0].max(p.col[1]).max(p.col[2]) > p.col[3];
            // Chunks are rough seven-sided pebbles, each cut differently.
            let sides: [[f32; 3]; 7] = if p.shape == Grain::Chunk { std::array::from_fn(|k| {
                let h = hash(k as i32, 7, p.id); let a = (k as f32 + (h & 255) as f32 / 400.0) * 0.8976; [a.cos(), a.sin(), 0.7 + ((h >> 8) & 255) as f32 / 900.0]
            }) } else { [[0.0; 3]; 7] };
            let x0 = (p.x - p.reach).max(0.0) as usize; let x1 = ((p.x + p.reach).ceil().max(0.0) as usize).min(ow);
            let y0 = ((p.y - p.reach).max(0.0) as usize).max(top); let y1 = ((p.y + p.reach).ceil().max(0.0) as usize).min(top + rows);
            for y in y0..y1 { for x in x0..x1 {
                let d = [x as f32 + 0.5 - p.x, y as f32 + 0.5 - p.y];
                let u = d[0] * ua[0] + d[1] * ua[1]; let v = d[0] * ub[0] + d[1] * ub[1];
                let ramp = |dist: f32| (dist / (2.0 * edge) + 0.5).clamp(0.0, 1.0);
                let mut tint = [1.0f32; 4];
                let cov = match p.shape {
                    Grain::Chunk => ramp((sides.iter().map(|k| k[2] - (u / ea * k[0] + v / eb * k[1])).fold(f32::MAX, f32::min) * (1.0 - round) + (0.88 - (u / ea).hypot(v / eb)) * round) * ea.min(eb)),
                    Grain::Pixel | Grain::Line => ramp(ea - u.abs()) * ramp(eb - v.abs()),
                    Grain::Disc => ramp((1.0 - (u / ea).hypot(v / eb)) * ea.min(eb)),
                    Grain::Mist => { let q = ((u / ea).powi(2) + (v / eb).powi(2)) / 2.2; (1.0 - q).max(0.0).powi(2) }
                    Grain::Shard => ramp((eb - v).min((v + eb) * 0.5 - u.abs() * eb / ea).min(v + eb)),
                    Grain::Triangle => ramp([[0.0, 1.0], [0.866_025_4, -0.5], [-0.866_025_4, -0.5]].iter().map(|k| 0.5 - (u / ea * k[0] + v / eb * k[1])).fold(f32::MAX, f32::min) * ea.min(eb)),
                    // Nearly clear in the middle with a bright rim.
                    Grain::Lens => { let q = (u / ea).hypot(v / eb); ramp((1.0 - q) * ea.min(eb)) * (0.1 + 0.9 * q.min(1.0).powi(5)) }
                    // Open-ended, so the next piece carries straight on.
                    Grain::Trail => ramp(eb - v.abs()) * (la - u.abs() + 0.5).clamp(0.0, 1.0) * mix(p.mix[0], p.mix[1], (u / la * 0.5 + 0.5).clamp(0.0, 1.0)),
                    Grain::Sprite => {
                        let (tu, tv) = (u / ea * 0.5 + 0.5, v / eb * 0.5 + 0.5);
                        if !(0.0..1.0).contains(&tu) || !(0.0..1.0).contains(&tv) { continue }
                        if let Some(t) = if p.mix[1] > 0.5 { pics.dust } else { pics.grain } {
                            // The outline is the picture's; the colour is a mix of the grain's and its own.
                            let t = t.at(tu * t.w as f32, tv * t.h as f32);
                            tint = std::array::from_fn(|k| if k == 3 { t[3] } else { mix(t[3], if p.col[k] > 1e-6 { t[k] * p.col[3] / p.col[k] } else { 0.0 }, p.mix[0]) });
                        }
                        1.0
                    }
                } * thin;
                if cov <= 0.0 { continue }
                if let Some((home, c)) = &p.tex {
                    let t = src.at(home[0] - sx + u / ea * cell * 0.5, home[1] - sy + v / eb * cell * 0.5);
                    for k in 0..4 { tint[k] = if c[k] > 0.004 { (t[k] / c[k]).min(3.0) } else { 1.0 } }
                    tint[3] = tint[3].min(1.0 / c[3]);
                }
                let o = &mut band[(y - top) * ow + x];
                let a = (p.col[3] * tint[3] * cov).min(1.0);
                if p.contact { for v in &mut o[..3] { *v *= 1.0 - a } continue }
                let under = o[3];
                for k in 0..3 {
                    let add = p.col[k] * tint[k] * cov;
                    o[k] = match p.blend { Blend::Normal => o[k] * (1.0 - a) + add, Blend::Add => o[k] + add, Blend::Screen => o[k] + add * (1.0 - o[k].clamp(0.0, 1.0)),
                        // These two act on what is behind the grain; over empty space it shows as normal.
                        Blend::Multiply => o[k] * (1.0 - a) + add * (1.0 - under) + add * o[k],
                        Blend::Overlay => o[k] * (1.0 - a) + add * (1.0 - under)
                            + if 2.0 * o[k] <= under { 2.0 * add * o[k] } else { (a * under - 2.0 * (under - o[k]) * (a - add)).max(0.0) },
                        Blend::Darken => (add * under).min(o[k] * a) + add * (1.0 - under) + o[k] * (1.0 - a),
                        Blend::Lighten => (add * under).max(o[k] * a) + add * (1.0 - under) + o[k] * (1.0 - a),
                    };
                }
                o[3] += a * (1.0 - o[3]);
                // Light brighter than its own coverage needs coverage too, or it clips to the wrong hue.
                if bright { o[3] = o[3].max(o[0].max(o[1]).max(o[2]).min(1.0)) }
            } }
        }
    });
    if s.master < 1.0 {
        let k = s.master.max(0.0); let none = [0.0; 4];
        out.px.par_iter_mut().enumerate().for_each(|(i, o)| { let b = back.map_or(&none, |b| &b.px[i]); for c in 0..4 { o[c] = mix(b[c], o[c], k) } });
    }
    out
}

fn wave_at(s: &Settings, q: &[f32; 3]) -> [f32; 3] {
    let sc = s.wave_scale.max(1.0); let d = s.wave_drift * s.time;
    [(q[0] - s.wind[0] * d) / sc, (q[1] - s.wind[1] * d) / sc, s.time * s.wave_rate]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn card() -> (Image, Frame) {
        let mut i = Image::new(200, 120);
        for y in 20..100 { for x in 30..170 { i.px[y * 200 + x] = [x as f32 / 200.0, 0.4, 0.2, 1.0] } }
        (i, Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [200.0, 120.0] })
    }
    const ORDERS: [Order; 7] = [Order::Sweep, Order::Radial, Order::Patches, Order::Scattered, Order::Brightness, Order::AlongPath, Order::Inward];
    fn ramp(now: f32) -> Clock { Clock::Real { samples: (0..=60).map(|i| (i as f32 * 0.1, (i as f32 / 20.0).min(1.0))).collect(), now, from_start: true } }
    fn seen(i: &Image) -> f32 { i.px.iter().map(|p| p[3]).sum() }

    #[test] fn zero_is_untouched() {
        let (i, f) = card(); let s = Settings { rim: 3.0, char: 1.0, soft: 0.5, ..Default::default() };
        assert!(render(&i, None, &[], &Clock::Amount(0.0), &s, f, 200, 120).px == i.px);
        assert!(render(&i, None, &[], &ramp(0.0), &s, f, 200, 120).px == i.px);
    }
    #[test] fn one_is_empty() {
        let (i, f) = card();
        for order in ORDERS { for explode in [false, true] {
            let s = Settings { order, explode, soft: 0.3, ..Default::default() };
            assert!(seen(&render(&i, None, &[], &Clock::Amount(1.0), &s, f, 200, 120)) == 0.0, "{order:?}");
        } }
    }
    #[test] fn repeatable_and_finite() {
        let (i, f) = card();
        let p = vec![vec![[0.0, 60.0], [100.0, 10.0], [200.0, 60.0]], vec![[0.0, 100.0], [200.0, 110.0]]];
        for (n, grain) in GRAINS.into_iter().enumerate() { for c in [Clock::Amount(0.5), ramp(1.3)] {
            let s = Settings { grain, dust_grain: grain, streak: 1.0, defocus: 40.0, rim: 1.0, path_pull: 0.7, path_from_start: n % 2 == 0, path_in_turn: n % 3 == 0,
                shadow: 0.5, glitter: 0.5, wave_size: 0.8, wave_fade: 0.5, depth: 300.0, order: ORDERS[n % 7], wind: [50.0, 0.0, 900.0], ..Default::default() };
            let a = render(&i, None, &p, &c, &s, f, 200, 120);
            assert!(a.px == render(&i, None, &p, &c, &s, f, 200, 120).px);
            assert!(a.px.iter().flatten().all(|v| v.is_finite()) && seen(&a) > 0.0, "{grain:?}");
        } }
    }
    #[test] fn cropped_equals_full() {
        let (i, f) = card(); let s = Settings { rim: 1.0, defocus: 20.0, depth: 200.0, ..Default::default() };
        let a = render(&i, None, &[], &ramp(1.0), &s, f, 200, 120);
        let b = render(&i, None, &[], &ramp(1.0), &s, Frame { out_origin: [40, 30], ..f }, 90, 50);
        for y in 0..50 { for x in 0..90 { for k in 0..4 { assert!((a.px[(y + 30) * 200 + x + 40][k] - b.px[y * 90 + x][k]).abs() < 1e-4) } } }
    }
    /// A slider left at one value still moves; grains outlive 100%, then die.
    #[test] fn keeps_moving() {
        let (i, f) = card(); let s = Settings::default();
        let still = |now: f32| Clock::Real { samples: (0..=60).map(|k| (k as f32 * 0.1, 0.4)).collect(), now, from_start: true };
        let r = |c: &Clock| render(&i, None, &[], c, &s, f, 200, 120);
        assert!(r(&still(0.2)).px != r(&still(0.8)).px);
        assert!(seen(&r(&ramp(2.1))) > 0.0);
        assert!(seen(&r(&ramp(5.9))) == 0.0);
    }
    /// Running the slider backwards brings every grain home without a jump.
    #[test] fn reassembles() {
        let v: Vec<(f32, f32)> = (0..=40).map(|k| (k as f32 * 0.1, 1.0 - k as f32 / 40.0)).collect();
        let a = real_age(&v, 1.0, true, 0.5).unwrap(); let b = real_age(&v, 1.9, true, 0.5).unwrap();
        assert!((a - 1.0).abs() < 1e-3 && (b - 0.1).abs() < 1e-3);
        assert!(real_age(&v, 2.1, true, 0.5).is_none());
    }
    /// A layer that starts at 100% and gathers later begins empty; one that never gathers still flies off.
    #[test] fn gathering_layer_starts_empty() {
        let (i, f) = card(); let s = Settings::default();
        let r = |low: Option<f32>, now: f32| {
            let mut samples: Vec<_> = (0..=40).map(|k| (k as f32 * 0.1, 1.0)).collect(); if let Some(l) = low { falls_later(&mut samples, l) }
            seen(&render(&i, None, &[], &Clock::Real { samples, now, from_start: true }, &s, f, 200, 120))
        };
        for now in [0.0, 0.04, 0.3] { assert!(r(None, now) > 0.0); assert!(r(Some(1.0), now) == r(None, now)); assert!(r(Some(0.0), now) == 0.0) }
        assert!(r(Some(0.5), 0.0) > 0.0 && r(Some(0.5), 0.0) < r(None, 0.0));
    }
    /// Glow must survive storage as straight alpha clipped at 1, or orange turns green.
    #[test] fn glow_keeps_its_hue_in_8_bit() {
        let (i, f) = card(); let s = Settings { rim: 1.4, rim_width: 0.24, soft: 0.13, dust: 0.0, density: 0.0, ..Default::default() };
        let o = render(&i, None, &[], &ramp(1.0), &s, f, 200, 120);
        assert!(o.px.iter().all(|p| p[3] >= 0.999 || p[..3].iter().all(|v| *v <= p[3] + 1e-4)));
    }
    #[test] fn blends_follow_the_standard_formulas() {
        // A grey layer with one still grain of half-red drawn on it.
        let mut i = Image::new(40, 40); for p in &mut i.px { *p = [0.6, 0.6, 0.6, 1.0] }
        let f = Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [40.0, 40.0] };
        let look = |blend| { let s = Settings { blend, order: Order::Sweep, raggedness: 0.0, soft: 0.002, cell: 40.0, size: 1.0, size_vary: 0.0, shrink: 0.0, fade: 0.0, tumble: 0.0, grain: Grain::Pixel, dust: 0.0,
            tint: [0.5, 0.0, 1.0], tint_mix: 1.0, wind: [0.0; 3], burst: 0.0, swirl: 0.0, wave: 0.0, three_d: false, life: 9.0, life_vary: 0.0, ..Default::default() };
            let seen = (1..500).map(|k| render(&i, None, &[], &Clock::Real { samples: vec![(0.0, 0.0), (1.0, k as f32 / 500.0)], now: 1.0, from_start: true }, &s, f, 40, 40))
                .flat_map(|o| o.px).filter(|p| p[3] >= 0.999).map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>(); seen };
        let has = |v: Vec<[f32; 3]>, w: [f32; 3]| v.iter().any(|p| (0..3).all(|k| (p[k] - w[k]).abs() < 0.01));
        assert!(has(look(Blend::Multiply), [0.3, 0.0, 0.6]));
        assert!(has(look(Blend::Overlay), [0.6, 0.2, 1.0]));
    }
    #[test] fn contact_shading_only_darkens() {
        let (i, f) = card(); let s = Settings { detail: 0.4, ..Default::default() };
        let a = render(&i, None, &[], &ramp(1.0), &s, f, 200, 120);
        let b = render(&i, None, &[], &ramp(1.0), &Settings { contact: 0.8, ..s }, f, 200, 120);
        assert!(a.px != b.px && a.px.iter().zip(&b.px).all(|(a, b)| (a[3] - b[3]).abs() < 1e-4 && (0..3).all(|k| b[k] <= a[k] + 1e-4)));
    }
    #[test] fn afterglow_dies_out() {
        let (i, f) = card(); let s = Settings { rim: 1.4, soft: 0.1, afterglow: 0.8, dust: 0.0, density: 0.0, ..Default::default() };
        assert!(seen(&render(&i, None, &[], &ramp(2.1), &s, f, 200, 120)) > 0.0);
        assert!(seen(&render(&i, None, &[], &ramp(3.0), &s, f, 200, 120)) == 0.0);
    }
    #[test] fn break_up_noise_is_even_and_off_grid() {
        let v: Vec<f32> = (0..250_000).map(|i| torn((i % 500) as f32 * 0.173, (i / 500) as f32 * 0.173, 1)).collect();
        let m = v.iter().sum::<f32>() / v.len() as f32; let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt();
        assert!(m.abs() < 0.03 && (sd - TORN_SPREAD).abs() < 0.03, "mean {m} spread {sd}");
    }
    #[test] fn path_order_runs_end_to_end() {
        let mut i = Image::new(200, 120);
        for y in 50..70 { for x in 0..200 { i.px[y * 200 + x] = [1.0; 4] } }
        let f = Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [200.0, 120.0] };
        let s = Settings { order: Order::AlongPath, raggedness: 0.0, wind: [0.0; 3], dust: 0.0, density: 0.0, ..Default::default() };
        let o = render(&i, None, &[vec![[0.0, 60.0], [200.0, 60.0]]], &ramp(1.0), &s, f, 200, 120);
        assert!(o.px[60 * 200 + 40][3] == 0.0 && o.px[60 * 200 + 160][3] == 1.0);
    }

    /// The largest and the average difference between two pictures.
    fn gap(a: &Image, b: &Image) -> (f32, f32) {
        let d: Vec<f32> = a.px.iter().zip(&b.px).flat_map(|(p, q)| (0..4).map(move |k| (p[k] - q[k]).abs())).collect();
        assert!(d.iter().all(|v| v.is_finite())); (d.iter().copied().fold(0.0, f32::max), d.iter().sum::<f32>() / d.len() as f32)
    }
    #[test]
    fn card_matches_processor() {
        if gpu::name().is_none() { eprintln!("no graphics card here: skipped"); return }
        let (i, f) = card(); let mut pic = Image::new(9, 7); for (k, p) in pic.px.iter_mut().enumerate() { *p = [k as f32 / 63.0, 0.5, 0.2, 1.0] }
        let paths = [vec![[0.0, 60.0], [90.0, 20.0], [200.0, 60.0]], vec![[20.0, 110.0], [180.0, 100.0]]];
        let mut pic2 = Image::new(5, 6); for (k, p) in pic2.px.iter_mut().enumerate() { let a = (k % 5) as f32 / 4.0; *p = [0.1 * a, k as f32 / 30.0 * a, 0.9 * a, a] }
        let mut worst = (0.0f32, 0.0f32);
        for (a, order) in ORDERS.into_iter().enumerate() { for (b, grain) in GRAINS.into_iter().enumerate() { for (c, blend) in BLENDS.into_iter().enumerate() {
            let n = a * 63 + b * 7 + c; let odd = |k: usize| f32::from(n / k % 2 == 1);
            let s = Settings { order, grain, blend, dust_grain: GRAINS[(b + 2) % 9], dust_blend: BLENDS[(c + 1) % 7], center: [100.0, 60.0], three_d: n % 7 != 0, explode: n % 11 == 0,
                rim: odd(1) * 1.5, char: odd(2), afterglow: odd(3) * 0.6, streak: odd(2), defocus: odd(4) * 20.0, depth: odd(4) * 200.0, shadow: odd(3) * 0.5, contact: odd(5) * 0.6,
                path_pull: odd(2) * 0.8, path_from_start: n % 4 == 0, path_in_turn: n % 8 == 3, wave_size: odd(3) * 0.5, wave_fade: odd(5) * 0.5, gravity: odd(1) * 200.0, rim_only: n % 29 == 5, grains_only: n % 13 == 4, seed: n as u32, time: 0.7,
                ember: odd(3) * 1.5, ember_blend: BLENDS[(c + 3) % 7], trail: odd(5), blur_steps: 1 + (n % 4) as u32, path_curve: odd(6) * 20.0, path_twist: odd(4), path_wave: 90.0, rim_blend: BLENDS[n % 5], grain_rim_blend: BLENDS[(n + 1) % 5],
                master: 1.0 - 0.4 * odd(7), opacity_vary: odd(6), pic_mix: odd(2) * 0.6, dust_pic_size: 2.0, nook: odd(6) * 0.7, cling: odd(4) * 0.3, round: odd(5) * 0.6, stray: odd(2) * 1.5, stray_spread: 1.3, core: odd(3) * 0.8, shadow_on_grains: n % 2 == 0, quality: (n % 4) as u32, ..Settings::default() };
            let clock = if n % 3 == 0 { Clock::Amount(0.45) } else { ramp(1.0) };
            let (fr, w, h) = if n % 2 == 0 { (f, 200, 120) } else { (Frame { out_origin: [-37, -21], ..f }, 263, 171) };
            let mut back = Image::new(w, h); for (k, p) in back.px.iter_mut().enumerate() { let v = (k % w) as f32 / w as f32; *p = [v, 0.3, 1.0 - v, 1.0] }
            let pics = Pics { grain: Some(&pic), dust: Some(&pic2), back: (n % 3 == 1).then_some(&back) };
            let go = |on| render_with(on, &i, pics, &paths, &clock, &s, fr, w, h);
            let g = gap(&go(false), &go(true)); worst = (worst.0.max(g.0), worst.1.max(g.1));
            assert!(g.1 < 2e-4, "{order:?} {grain:?} {blend:?} #{n}: {g:?}");
        } } }
        eprintln!("worst single value {:.4}, worst average {:.6}", worst.0, worst.1);
        // Several frames at once, with the card failing part way through: every frame still arrives, and it is the right one.
        let s = Settings { center: [100.0, 60.0], ..looks::get(18) };
        std::thread::scope(|t| for k in 0..24usize { let (i, s) = (&i, &s); t.spawn(move || {
            if k == 9 { gpu::break_card() }
            let c = ramp(0.5 + k as f32 * 0.05); let g = gap(&render(i, None, &[], &c, s, f, 200, 120), &render_with(true, i, Pics::default(), &[], &c, s, f, 200, 120));
            assert!(g.1 < 2e-4, "frame {k}: {g:?}");
        }); });
        assert!(gpu::name().is_some());
    }
}

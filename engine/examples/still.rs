//! One look on a raw RGBA picture of any size: still <in.rgba> <width> <height> <look> <amount 0-1> <out.ppm>
use scatterfall_engine::*;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let n = |i: usize| a[i].parse::<f32>().unwrap();
    let (w, h) = (n(2) as usize, n(3) as usize); let raw = std::fs::read(&a[1]).unwrap(); let mut src = Image::new(w, h);
    for (p, b) in src.px.iter_mut().zip(raw.chunks(4)) { let v = b[3] as f32 / 255.0; *p = [b[0] as f32 / 255.0 * v, b[1] as f32 / 255.0 * v, b[2] as f32 / 255.0 * v, v] }
    let now = n(5) * 2.4; let clock = Clock::Real { samples: (0..=100).map(|i| (i as f32 * 0.04, (i as f32 * 0.04 / 2.4).min(1.0))).collect(), now, from_start: true };
    let s = Settings { time: now, center: [w as f32 / 2.0, h as f32 / 2.0], ..looks::get(n(4) as usize) };
    let t = std::time::Instant::now();
    let o = render(&src, None, &[], &clock, &s, Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [w as f32, h as f32] }, w, h);
    println!("{:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
    let mut f = format!("P6 {w} {h} 255\n").into_bytes(); for p in &o.px { f.extend([0, 1, 2].map(|k| (p[k].clamp(0.0, 1.0) * 255.0) as u8)) }
    std::fs::write(&a[6], f).unwrap();
}

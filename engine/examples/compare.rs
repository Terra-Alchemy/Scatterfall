//! Plays the reference-style looks, 3 seconds each at 25 fps, as raw 1920x1080 RGB on standard output: compare <art.rgba>
//! Pipe it into ffmpeg -f rawvideo -pix_fmt rgb24 -s 1920x1080 -r 25 -i -
use scatterfall_engine::*;
use std::io::Write;
fn main() {
    let (w, h) = (1920usize, 1080usize);
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut src = Image::new(w, h);
    for (p, b) in src.px.iter_mut().zip(raw.chunks(4)) { let a = b[3] as f32 / 255.0; *p = [b[0] as f32 / 255.0 * a, b[1] as f32 / 255.0 * a, b[2] as f32 / 255.0 * a, a] }
    let mut out = std::io::stdout().lock(); let mut f = Vec::with_capacity(w * h * 3);
    for look in 12..19 { for k in 0..75 {
        let now = k as f32 / 25.0;
        let clock = Clock::Real { samples: (0..=150).map(|i| { let t = i as f32 / 25.0; (t, ((t - 0.2) / 2.4).clamp(0.0, 1.0)) }).collect(), now, from_start: true };
        let s = Settings { time: now, center: [960.0, 540.0], ..looks::get(look) };
        let o = render(&src, None, &[], &clock, &s, Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [w as f32, h as f32] }, w, h);
        f.clear();
        // Straight alpha clipped at 1, as an 8-bit project stores it.
        for p in &o.px { let a = p[3]; f.extend([0, 1, 2].map(|k| { let v = if a > 0.0 { (p[k] / a).min(1.0) * a } else { 0.0 }; ((v + [0.035, 0.035, 0.05][k] * (1.0 - a)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8 })) }
        out.write_all(&f).unwrap();
    } }
}

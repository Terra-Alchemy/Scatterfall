//! Renders every look on a raw 1920x1080 RGBA picture: sheet <art.rgba> <output folder> [seconds]
use scatterfall_engine::*;
use std::{io::Write, time::Instant};
fn main() {
    let arg: Vec<String> = std::env::args().collect();
    let (w, h) = (1920usize, 1080usize);
    let raw = std::fs::read(&arg[1]).unwrap();
    let mut src = Image::new(w, h);
    for (p, b) in src.px.iter_mut().zip(raw.chunks(4)) { let a = b[3] as f32 / 255.0; *p = [b[0] as f32 / 255.0 * a, b[1] as f32 / 255.0 * a, b[2] as f32 / 255.0 * a, a] }
    let now: f32 = arg.get(3).map_or(1.6, |v| v.parse().unwrap());
    let path: Vec<[f32; 2]> = (0..60).map(|i| { let t = i as f32 / 59.0; [560.0 - (t * 4.0).sin() * 260.0, 430.0 - t * 430.0] }).collect();
    let path2: Vec<[f32; 2]> = (0..60).map(|i| { let t = i as f32 / 59.0; [1250.0 + (t * 4.0).sin() * 260.0, 430.0 - t * 430.0] }).collect();
    let clock = Clock::Real { samples: (0..=120).map(|i| { let t = i as f32 / 30.0; (t, (t / 3.0).min(1.0)) }).collect(), now, from_start: true };
    for (i, name) in looks::NAMES.iter().enumerate() {
        let s = Settings { time: now, center: [960.0, 540.0], ..looks::get(i) };
        let t = Instant::now();
        let o = render(&src, None, &[path.clone(), path2.clone()], &clock, &s, Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [w as f32, h as f32] }, w, h);
        println!("{name}: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}/{i:02}.ppm", arg[2])).unwrap());
        write!(f, "P6 {w} {h} 255\n").unwrap();
        for p in &o.px { f.write_all(&[0, 1, 2].map(|k| ((p[k] + [0.035, 0.035, 0.045][k] * (1.0 - p[3])).clamp(0.0, 1.0) * 255.0) as u8)).unwrap() }
    }
}

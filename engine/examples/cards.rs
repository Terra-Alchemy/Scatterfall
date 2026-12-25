//! Times the graphics card against the processor and compares their pictures, look by look:
//! cards <in.rgba> <width> <height>
use scatterfall_engine::*;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let (w, h): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let raw = std::fs::read(&a[1]).unwrap(); let mut src = Image::new(w, h);
    for (p, b) in src.px.iter_mut().zip(raw.chunks(4)) { let v = b[3] as f32 / 255.0; *p = [b[0] as f32 / 255.0 * v, b[1] as f32 / 255.0 * v, b[2] as f32 / 255.0 * v, v] }
    let t = std::time::Instant::now(); println!("{:?}, ready in {:.0} ms", gpu::name(), t.elapsed().as_secs_f32() * 1000.0);
    println!("{:<16} {:>9} {:>9}   match (dB), pixels off by more than 8/255", "look", "processor", "card");
    for (n, name) in looks::NAMES.iter().enumerate() { for amount in [0.2f32, 0.6] {
        let now = amount * 2.4; let clock = Clock::Real { samples: (0..=100).map(|i| (i as f32 * 0.04, (i as f32 * 0.04 / 2.4).min(1.0))).collect(), now, from_start: true };
        let s = Settings { time: now, center: [w as f32 / 2.0, h as f32 / 2.0], ..looks::get(n) };
        let path = vec![vec![[0.0, h as f32 * 0.7], [w as f32 * 0.5, h as f32 * 0.3], [w as f32, h as f32 * 0.6]]];
        let go = |card: bool| { let mut best = f32::MAX; let mut o = None; for _ in 0..3 { let t = std::time::Instant::now();
            o = Some(render_with(card, &src, Pics::default(), &path, &clock, &s, Frame { src_origin: [0, 0], out_origin: [0, 0], layer: [w as f32, h as f32] }, w, h)); best = best.min(t.elapsed().as_secs_f32() * 1000.0) } (o.unwrap(), best) };
        let ((x, tx), (y, ty)) = (go(false), go(true));
        let (mut e, mut off) = (0.0f64, 0usize);
        for (p, q) in x.px.iter().zip(&y.px) { let mut m = 0.0f32; for k in 0..4 { let d = (p[k].clamp(0.0, 1.0) - q[k].clamp(0.0, 1.0)).abs(); e += (d * d) as f64; m = m.max(d) } off += usize::from(!(m <= 8.0 / 255.0)) }
        println!("{name:<16} {tx:>6.0} ms {ty:>6.0} ms   {:.1}  {off} ({:.4}%)", -10.0 * (e / (x.px.len() * 4) as f64).max(1e-12).log10(), off as f64 * 100.0 / x.px.len() as f64);
    } }
}

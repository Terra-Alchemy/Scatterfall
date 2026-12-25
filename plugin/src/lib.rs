//! After Effects wrapper around the Scatterfall engine.
use after_effects as ae;
mod room;
use rayon::prelude::*;
use scatterfall_engine::{BLENDS, Clock, Frame, Grain, GRAINS, Image, Order, Pics, Settings, falls_later, gpu, looks, render_with};

#[derive(Eq, PartialEq, Hash, Clone, Copy, Debug)]
enum Ctl {
    Look, Material, Reroll, Amount, Motion, Life, LifeVary, Longer, Quality, Master, Seed, Space,
    BreakA, Order, Angle, Center, Ragged, Clump, Detail, Explode, Blast, BreakZ,
    GrainA, Shape, Sprite, PicMix, PicSize, AutoSize, Cell, Density, Size, Vary, Round, Shrink, Opacity, OpacityVary, FadeIn, Fade, FadeCurve, FadeEase, Tumble, Glitter, GlitterRate, Tint, TintMix, GrainBlend, GrainZ,
    DustA, Dust, DustShape, DustSprite, DustPicMix, DustPicSize, DustSize, DustLife, DustOpacity, DustOpacityVary, DustOwn, DustVary, DustLifeVary, DustShrink, DustFadeIn, DustFade, DustTumble, DustGlitter, DustGlitterRate, DustColor, DustMix, DustGlow, DustBlend, Stray, StrayLife, StraySpread, StrayOpacity, StraySize, StrayGlow, DustZ,
    EmberA, Ember, EmberSize, EmberLife, EmberColor, EmberMix, EmberGlow, EmberBlend, EmberZ,
    ForceA, Heading, Cling, WindX, WindY, WindZ, Gravity, Drag, Burst, Swirl, SwirlScale, SwirlRate, ForceZ,
    WaveA, Wave, WaveScale, WaveRate, WaveDetail, WaveDrift, WaveSize, WaveFade, WaveZ,
    GuideA, Guide, Guide2, InTurn, Join, Pull, GuideSpeed, Spread, Curve, Twist, PathWave, GuideZ,
    RimA, Soft, Rim, RimWidth, RimColor, Char, Afterglow, RimBlend, GrainRimBlend, DustRimBlend, RimOnly, RimZ,
    ShadeA, Shadow, ShadowOn, ShadowDist, ShadowAngle, ShadowSoft, ShadowColor, Contact, ContactSize, Core, CoreSize, Nook, NookSize, NookDist, NookAngle, ShadeZ,
    LensA, Lens, Depth, Focus, Defocus, Streak, Shutter, CompShutter, BlurSteps, Trail, TrailLen, LensZ,
    OutA, Backdrop, GrainsOnly, Overflow, Device, OutZ,
}

#[derive(Default)]
struct Plugin {}
ae::define_effect!(Plugin, (), Ctl);

type Ps<'a> = ae::Parameters<'a, Ctl>;

fn slider(ps: &mut Ps, id: Ctl, name: &str, valid: (f32, f32), shown: (f32, f32), def: f64, prec: i16) -> Result<(), Error> {
    ps.add(id, name, ae::FloatSliderDef::setup(|f| {
        f.set_valid_min(valid.0); f.set_valid_max(valid.1);
        f.set_slider_min(shown.0); f.set_slider_max(shown.1);
        f.set_default(def); f.set_value(def); f.set_precision(prec);
    }))
}
fn check(ps: &mut Ps, id: Ctl, name: &str) -> Result<(), Error> {
    ps.add(id, name, ae::CheckBoxDef::setup(|f| { f.set_default(false); f.set_label(""); }))
}
fn popup(ps: &mut Ps, id: Ctl, name: &str, items: &[&str]) -> Result<(), Error> { popup_at(ps, id, name, items, 1) }
fn popup_at(ps: &mut Ps, id: Ctl, name: &str, items: &[&str], start: i32) -> Result<(), Error> {
    ps.add(id, name, ae::PopupDef::setup(|f| { f.set_options(items); f.set_default(start); }))
}
/// A menu that sets other controls when something is chosen from it.
fn menu(ps: &mut Ps, id: Ctl, name: &str, items: &[&str]) -> Result<(), Error> {
    let mut all = vec!["Choose..."]; all.extend(items);
    ps.add_with_flags(id, name, ae::PopupDef::setup(|f| { f.set_options(&all); f.set_default(1); }), ae::ParamFlag::SUPERVISE | ae::ParamFlag::CANNOT_TIME_VARY, ae::ParamUIFlags::empty())
}
fn angle(ps: &mut Ps, id: Ctl, name: &str, def: f32) -> Result<(), Error> { ps.add(id, name, ae::AngleDef::setup(|f| { f.set_default(def); })) }
fn radians(ps: &Ps, id: Ctl) -> Result<f32, Error> { Ok(f32::from(ps.get(id)?.as_angle()?.value()).to_radians()) }
fn color(ps: &mut Ps, id: Ctl, name: &str, c: [f32; 3]) -> Result<(), Error> {
    ps.add(id, name, ae::ColorDef::setup(|f| { f.set_default(rgb8(c)); }))
}
fn rgb8(c: [f32; 3]) -> ae::Pixel8 { let v = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8); ae::Pixel8 { alpha: 255, red: v[0], green: v[1], blue: v[2] } }
fn num(ps: &Ps, id: Ctl) -> Result<f32, Error> { Ok(ps.get(id)?.as_float_slider()?.value() as f32) }
fn on(ps: &Ps, id: Ctl) -> Result<bool, Error> { Ok(ps.get(id)?.as_checkbox()?.value()) }
fn pick(ps: &Ps, id: Ctl) -> Result<i32, Error> { Ok(ps.get(id)?.as_popup()?.value()) }
fn rgb(ps: &Ps, id: Ctl) -> Result<[f32; 3], Error> { let c = ps.get(id)?.as_color()?.value(); Ok([c.red, c.green, c.blue].map(|v| v as f32 / 255.0)) }

const ORDERS: [Order; 7] = [Order::Sweep, Order::Radial, Order::Patches, Order::Scattered, Order::Brightness, Order::AlongPath, Order::Inward];
const GRAIN_NAMES: [&str; 9] = ["Chunk", "Pixel", "Disc", "Mist", "Shard", "Picture Layer", "Line", "Triangle", "Lens"];
const BLEND_NAMES: [&str; 7] = ["Normal", "Add", "Screen", "Multiply", "Overlay", "Darken", "Lighten"];
const HEADINGS: [&str; 9] = ["Right", "Left", "Up", "Down", "Outward", "Explosion", "Pulled Inward", "Flow Field", "Along Guide Mask"];
fn choice<T: Copy>(ps: &Ps, id: Ctl, all: &[T]) -> Result<T, Error> { Ok(all[(pick(ps, id)? - 1).clamp(0, all.len() as i32 - 1) as usize]) }
fn index<T: PartialEq>(all: &[T], v: &T) -> i32 { all.iter().position(|x| x == v).unwrap_or(0) as i32 + 1 }

/// Every slider a look sets, as shown in the panel.
fn numbers(s: &Settings) -> Vec<(Ctl, f32)> {
    use Ctl::*;
    vec![(Life, s.life), (LifeVary, s.life_vary * 100.0), (Ragged, s.raggedness * 100.0), (Clump, s.clump), (Detail, s.detail * 100.0), (Blast, s.blast),
        (Cell, s.cell), (Density, s.density * 100.0), (Size, s.size * 100.0), (Vary, s.size_vary * 100.0), (Shrink, s.shrink * 100.0), (FadeIn, s.fade_in * 100.0), (Fade, s.fade * 100.0),
        (Tumble, s.tumble * 100.0), (Glitter, s.glitter * 100.0), (GlitterRate, s.glitter_rate), (TintMix, s.tint_mix * 100.0),
        (Dust, s.dust * 100.0), (DustSize, s.dust_size), (DustLife, s.dust_life * 100.0), (DustMix, s.dust_mix * 100.0), (DustGlow, s.dust_glow * 100.0),
        (WindX, s.wind[0]), (WindY, s.wind[1]), (WindZ, s.wind[2]), (Gravity, s.gravity), (Drag, s.drag), (Burst, s.burst),
        (Swirl, s.swirl), (SwirlScale, s.swirl_scale), (SwirlRate, s.swirl_rate),
        (Wave, s.wave), (WaveScale, s.wave_scale), (WaveRate, s.wave_rate), (WaveDetail, s.wave_detail as f32), (WaveDrift, s.wave_drift * 100.0), (WaveSize, s.wave_size * 100.0), (WaveFade, s.wave_fade * 100.0),
        (Pull, s.path_pull * 100.0), (GuideSpeed, s.path_speed), (Spread, s.path_spread),
        (Soft, s.soft * 100.0), (Rim, s.rim * 100.0), (RimWidth, s.rim_width * 100.0), (Char, s.char * 100.0), (Afterglow, s.afterglow),
        (Shadow, s.shadow * 100.0), (ShadowDist, s.shadow_dist), (ShadowSoft, s.shadow_soft), (Contact, s.contact * 100.0), (ContactSize, s.contact_size),
        (Lens, s.lens), (Depth, s.depth), (Focus, s.focus), (Defocus, s.defocus), (Streak, s.streak * 100.0),
        (Master, s.master * 100.0), (PicMix, s.pic_mix * 100.0), (PicSize, s.pic_size * 100.0), (Opacity, s.opacity * 100.0), (OpacityVary, s.opacity_vary * 100.0), (FadeCurve, s.fade_curve * 100.0), (FadeEase, s.fade_ease * 100.0),
        (DustPicMix, s.dust_pic_mix * 100.0), (DustPicSize, s.dust_pic_size * 100.0), (DustOpacity, s.dust_opacity * 100.0), (DustOpacityVary, s.dust_opacity_vary * 100.0), (DustVary, s.dust_size_vary * 100.0), (DustLifeVary, s.dust_life_vary * 100.0),
        (DustShrink, s.dust_shrink * 100.0), (DustFadeIn, s.dust_fade_in * 100.0), (DustFade, s.dust_fade * 100.0), (DustTumble, s.dust_tumble * 100.0), (DustGlitter, s.dust_glitter * 100.0), (DustGlitterRate, s.dust_glitter_rate),
        (Ember, s.ember * 100.0), (EmberSize, s.ember_size), (EmberLife, s.ember_life * 100.0), (EmberMix, s.ember_mix * 100.0), (EmberGlow, s.ember_glow * 100.0),
        (Curve, s.path_curve), (Twist, s.path_twist * 100.0), (PathWave, s.path_wave), (Round, s.round * 100.0), (Stray, s.stray * 100.0), (StrayLife, s.stray_life * 100.0), (StraySpread, s.stray_spread * 100.0), (StrayOpacity, s.stray_opacity * 100.0), (StraySize, s.stray_size * 100.0), (StrayGlow, s.stray_glow * 100.0), (Cling, s.cling), (Core, s.core * 100.0), (CoreSize, s.core_size * 100.0), (Nook, s.nook * 100.0), (NookSize, s.nook_size), (NookDist, s.nook_dist), (Trail, s.trail * 100.0), (TrailLen, s.trail_len)]
}

fn set_num(ps: &mut Ps, id: Ctl, v: f32) -> Result<(), Error> { let mut p = ps.get_mut(id)?; p.as_float_slider_mut()?.set_value(v as f64); p.set_value_changed(); Ok(()) }
fn set_pick(ps: &mut Ps, id: Ctl, v: i32) -> Result<(), Error> { let mut p = ps.get_mut(id)?; p.as_popup_mut()?.set_value(v); p.set_value_changed(); Ok(()) }
fn set_on(ps: &mut Ps, id: Ctl, v: bool) -> Result<(), Error> { let mut p = ps.get_mut(id)?; p.as_checkbox_mut()?.set_value(v); p.set_value_changed(); Ok(()) }

/// Changes what the pieces are made of; how they break up and move stays.
fn apply_material(ps: &mut Ps, s: &Settings) -> Result<(), Error> {
    use Ctl::*;
    let mine = [Cell, Density, Size, Vary, Shrink, Tumble, Dust, DustSize, Ember, EmberSize, EmberGlow];
    for (id, v) in numbers(s) { if mine.contains(&id) { set_num(ps, id, v)? } }
    set_pick(ps, Shape, index(&GRAINS, &s.grain))?; set_pick(ps, DustShape, index(&GRAINS, &s.dust_grain))?; set_pick(ps, Material, 1)
}
/// Points everything one way, keeping about the strength there was.
fn apply_heading(ps: &mut Ps, n: usize) -> Result<(), Error> {
    use Ctl::*;
    let force = num(ps, WindX)?.hypot(num(ps, WindY)?); let force = if force < 1.0 { 400.0 } else { force }; let blast = num(ps, Blast)?.max(300.0);
    let (x, y) = [(force, 0.0), (-force, 0.0), (0.0, -force), (0.0, force)].get(n).copied().unwrap_or((0.0, 0.0));
    set_num(ps, WindX, x)?; set_num(ps, WindY, y)?; set_on(ps, Explode, n == 5)?;
    set_num(ps, Pull, if n == 8 { 100.0 } else { 0.0 })?;
    match n { 4 => { set_pick(ps, Order, 2)?; set_num(ps, Blast, blast)? } 5 => set_num(ps, Blast, blast)?, 6 => { set_pick(ps, Order, 7)?; set_num(ps, Blast, blast.max(1500.0))? }
        7 => { set_num(ps, Swirl, 260.0)?; set_num(ps, SwirlScale, 330.0)?; set_num(ps, SwirlRate, 0.12)? } 8 => set_pick(ps, Order, 6)?, _ => {} }
    // Leaving a round direction: back to a sweep, or the pieces would still fly outward.
    if (n < 4 || n == 7) && matches!(pick(ps, Order)?, 2 | 7) { set_pick(ps, Order, 1)? }
    set_pick(ps, Heading, 1)
}

fn apply_look(ps: &mut Ps, s: &Settings) -> Result<(), Error> {
    let own = [s.dust_size_vary, s.dust_life_vary, s.dust_shrink, s.dust_tumble, s.dust_fade_in, s.dust_fade, s.dust_glitter] != [s.size_vary, s.life_vary, s.shrink, s.tumble, s.fade_in, s.fade, s.glitter];
    for (id, v) in numbers(s) { set_num(ps, id, v)? }
    for (id, v) in [(Ctl::Order, index(&ORDERS, &s.order)), (Ctl::Shape, index(&GRAINS, &s.grain)), (Ctl::DustShape, index(&GRAINS, &s.dust_grain)),
        (Ctl::GrainBlend, index(&BLENDS, &s.blend)), (Ctl::DustBlend, index(&BLENDS, &s.dust_blend)), (Ctl::Space, if s.three_d { 1 } else { 2 }),
        (Ctl::Join, if s.path_from_start { 1 } else { 2 }), (Ctl::Look, 1), (Ctl::EmberBlend, index(&BLENDS, &s.ember_blend)),
        (Ctl::RimBlend, index(&BLENDS, &s.rim_blend)), (Ctl::GrainRimBlend, index(&BLENDS, &s.grain_rim_blend)), (Ctl::DustRimBlend, index(&BLENDS, &s.dust_rim_blend))] { set_pick(ps, id, v)? }
    for (id, v) in [(Ctl::Explode, s.explode), (Ctl::RimOnly, s.rim_only), (Ctl::GrainsOnly, s.grains_only), (Ctl::DustOwn, own)] { set_on(ps, id, v)? }
    for (id, v) in [(Ctl::Tint, s.tint), (Ctl::DustColor, s.dust_color), (Ctl::EmberColor, s.ember_color), (Ctl::RimColor, s.rim_color), (Ctl::ShadowColor, s.shadow_color)] {
        let mut p = ps.get_mut(id)?; p.as_color_mut()?.set_value(rgb8(v)); p.set_value_changed();
    }
    Ok(())
}

/// `back` takes layer pixels to pixels of the backdrop; `shutter` is the composition's own angle, when wanted.
struct Layout { src: [i32; 2], out: [i32; 2], back_src: [i32; 2], back: [f64; 6], shutter: Option<f32>, pace: f32, clock: Clock }

fn seconds(ps: &Ps) -> Result<f32, Error> { Ok(num(ps, Ctl::Life)? * num(ps, Ctl::Longer)? / 100.0) }

/// Where the backdrop layer sits relative to this one: x' = a x + c y + e, y' = b x + d y + f.
/// Only position, scale, turn and parenting count; a camera's perspective does not.
fn backdrop_at(ps: &Ps, d: &InData) -> Result<Option<[f64; 6]>, Error> {
    let Some(i) = ps.index(Ctl::Backdrop) else { return Ok(None) };
    let near = ae::aegp::suites::PFInterface::new()?; let layers = ae::aegp::suites::Layer::new()?; let streams = ae::aegp::suites::Stream::new()?;
    let me = near.effect_layer(d.effect_ref())?; let when = near.convert_effect_to_comp_time(d.effect_ref(), d.current_time(), d.time_scale())?;
    let effect = near.new_effect_for_effect(d.effect_ref(), plugin_id()?)?;
    let stream = streams.new_effect_stream_by_index(&effect, plugin_id()?, i as i32)?;
    let ae::aegp::StreamValue::LayerId(id) = streams.new_stream_value(&stream, plugin_id()?, ae::aegp::TimeMode::CompTime, when, false)? else { return Ok(None) };
    if id == 0 { return Ok(None) }
    let other = layers.layer_from_layer_id(&layers.layer_parent_comp(&me)?, id as _)?;
    let flat = |m: ae::Matrix4| { let m: ae::sys::A_Matrix4 = m.into(); let m = m.mat; [m[0][0], m[0][1], m[1][0], m[1][1], m[3][0], m[3][1]] };
    let (a, b) = (flat(layers.layer_to_world_xform(&me, when)?), flat(layers.layer_to_world_xform(&other, when)?));
    Ok(between(a, b))
}
/// First through `a`, then back through `b`.
fn between(a: [f64; 6], b: [f64; 6]) -> Option<[f64; 6]> {
    let det = b[0] * b[3] - b[1] * b[2]; if det.abs() < 1e-9 { return None }
    let undo = |x: f64, y: f64| [(x * b[3] - y * b[2]) / det, (y * b[0] - x * b[1]) / det];
    let (x, y, o) = (undo(a[0], a[1]), undo(a[2], a[3]), undo(a[4] - b[4], a[5] - b[5]));
    Some([x[0], x[1], y[0], y[1], o[0], o[1]])
}
/// The backdrop as it falls on the output picture.
fn lay_under(b: &Image, l: &Layout, k: (f32, f32), w: usize, h: usize) -> Image {
    let mut out = Image::new(w, h); if b.w == 0 || b.h == 0 { return out }
    let (m, kx, ky) = (l.back, k.0 as f64, k.1 as f64);
    let get = |x: i64, y: i64| if x < 0 || y < 0 || x >= b.w as i64 || y >= b.h as i64 { [0.0; 4] } else { b.px[y as usize * b.w + x as usize] };
    out.px.par_chunks_mut(w).enumerate().for_each(|(y, row)| for (x, o) in row.iter_mut().enumerate() {
        let (u, v) = ((x as f64 + 0.5 + l.out[0] as f64) / kx, (y as f64 + 0.5 + l.out[1] as f64) / ky);
        let (u, v) = ((m[0] * u + m[2] * v + m[4]) * kx - 0.5 - l.back_src[0] as f64, (m[1] * u + m[3] * v + m[5]) * ky - 0.5 - l.back_src[1] as f64);
        // Whole-pixel positions stay exactly sharp.
        let (u, v) = ((u * 1024.0).round() / 1024.0, (v * 1024.0).round() / 1024.0);
        let (i, j) = (u.floor(), v.floor()); let (fu, fv) = ((u - i) as f32, (v - j) as f32); let (i, j) = (i as i64, j as i64);
        let (p, q, r, s) = (get(i, j), get(i + 1, j), get(i, j + 1), get(i + 1, j + 1));
        *o = std::array::from_fn(|c| (p[c] * (1.0 - fu) + q[c] * fu) * (1.0 - fv) + (r[c] * (1.0 - fu) + s[c] * fu) * fv);
    });
    out
}
fn plugin_id() -> Result<ae::aegp::PluginId, Error> {
    static ID: std::sync::OnceLock<ae::aegp::PluginId> = std::sync::OnceLock::new();
    if let Some(v) = ID.get() { return Ok(*v) }
    let v = ae::aegp::suites::Utility::new()?.register_with_aegp("Scatterfall")?; Ok(*ID.get_or_init(|| v))
}
fn comp_shutter(d: &InData) -> Result<f32, Error> {
    let layers = ae::aegp::suites::Layer::new()?; let me = ae::aegp::suites::PFInterface::new()?.effect_layer(d.effect_ref())?;
    let r: ae::sys::A_Ratio = ae::aegp::suites::Comp::new()?.comp_shutter_angle_phase(&layers.layer_parent_comp(&me)?)?.0.into();
    Ok(r.num as f32 / r.den.max(1) as f32)
}

/// The looks are tuned for a wipe this long, in seconds.
const TUNED: f32 = 2.4;
/// How fast time runs for the grains: a quicker wipe throws them quicker, so a given Scatter % looks the same at any speed.
fn pace(ps: &Ps, d: &InData) -> Result<f32, Error> {
    if pick(ps, Ctl::Motion)? != 3 { return Ok(1.0) }
    // Always the same moments whichever frame is asked for, or grains would jump between frames.
    let at = |t: f64| Ok::<_, Error>((t, ps.get_at(Ctl::Amount, Some(t.round() as i32), None, None)?.as_float_slider()?.value() / 100.0));
    let look = |from: f64, to: f64, n: usize| (0..=n).map(|i| at(from + (to - from) * i as f64 / n as f64)).collect::<Result<Vec<_>, Error>>();
    let all = look(0.0, unsafe { (*d.as_ptr()).total_time }.max(1) as f64, 160)?;
    let moving = |w: &[(f64, f64)]| (w[1].1 - w[0].1).abs() > 1e-6;
    let (Some(a), Some(b)) = (all.windows(2).position(moving), all.windows(2).rposition(moving)) else { return Ok(1.0) };
    // A quick wipe in a long layer falls between two coarse samples, so close in on it.
    let near = look(all[a].0, all[b + 1].0, 160)?;
    Ok(wipe_speed(&near).map_or(1.0, |v| (v * d.time_scale().max(1) as f64 * TUNED as f64).clamp(0.02, 50.0) as f32))
}
/// Typical change per unit of time while changing, counting each moment by how much it changes.
fn wipe_speed(v: &[(f64, f64)]) -> Option<f64> {
    let (mut sum, mut all) = (0.0, 0.0);
    for w in v.windows(2) { let (dt, dv) = (w[1].0 - w[0].0, (w[1].1 - w[0].1).abs()); if dt > 0.0 { sum += dv * dv / dt; all += dv } }
    (all > 1e-6).then(|| sum / all)
}

/// Scatter % now, plus its recent past and near future so released grains keep travelling.
fn clock(ps: &Ps, d: &InData, pace: f32) -> Result<Clock, Error> {
    if pick(ps, Ctl::Motion)? == 2 { return Ok(Clock::Amount(num(ps, Ctl::Amount)? / 100.0)) }
    let (scale, now) = (d.time_scale().max(1), d.current_time());
    let step = (d.time_step().abs() as f32).max(scale as f32 / 120.0);
    let ember = if num(ps, Ctl::Ember)? > 0.0 { num(ps, Ctl::EmberLife)? / 100.0 } else { 0.0 };
    let stray = if num(ps, Ctl::Stray)? > 0.0 { num(ps, Ctl::StrayLife)? / 100.0 } else { 0.0 };
    let span = seconds(ps)? * (num(ps, Ctl::DustLife)? / 100.0).max(1.0).max(ember).max(stray) * scale as f32 / pace;
    let n = ((span / step).ceil() as i32 + 1).clamp(2, 240); let step = (span / (n - 1) as f32).max(1.0);
    let start = now.min(0);
    let mut times: Vec<i32> = (-n..=n).map(|i| now + (i as f32 * step) as i32).map(|t| t.max(start)).collect();
    times.dedup();
    let from_start = times[0] <= start;
    let mut samples = Vec::with_capacity(times.len());
    for t in times {
        let v = if t == now { num(ps, Ctl::Amount)? } else { ps.get_at(Ctl::Amount, Some(t), None, None)?.as_float_slider()?.value() as f32 };
        samples.push((t as f32 / scale as f32 * pace, v / 100.0));
    }
    // Grains out since the first frame either just left or are on their way home; the rest of the layer tells which.
    if from_start && samples.iter().all(|s| s.1 > 0.0) {
        let end = unsafe { (*d.as_ptr()).total_time }; let from = now + span as i32; let mut low = f32::MAX;
        if end > from { for i in 0..=160i64 {
            let t = from + ((end - from) as i64 * i / 160) as i32;
            low = low.min(ps.get_at(Ctl::Amount, Some(t), None, None)?.as_float_slider()?.value() as f32 / 100.0);
        } }
        falls_later(&mut samples, low);
    }
    Ok(Clock::Real { samples, now: now as f32 / scale as f32 * pace, from_start })
}

fn read(l: &ae::Layer) -> Image {
    let (w, h, stride, depth) = (l.width(), l.height(), l.row_bytes().unsigned_abs(), l.bit_depth());
    let mut img = Image::new(w, h);
    if w == 0 || h == 0 { return img }
    let bytes = l.buffer();
    img.px.par_chunks_mut(w).zip(bytes.par_chunks(stride)).for_each(|(row, b)| for (x, o) in row.iter_mut().enumerate() {
        // Pixels are stored alpha first.
        let v: [f32; 4] = match depth {
            8 => std::array::from_fn(|k| b[x * 4 + k] as f32 / 255.0),
            16 => std::array::from_fn(|k| { let i = x * 8 + k * 2; u16::from_ne_bytes([b[i], b[i + 1]]) as f32 / 32768.0 }),
            _ => std::array::from_fn(|k| { let i = x * 16 + k * 4; f32::from_ne_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }),
        };
        // After Effects supplies straight alpha; the engine works premultiplied.
        *o = [v[1] * v[0], v[2] * v[0], v[3] * v[0], v[0]];
    });
    img
}
fn write(l: &mut ae::Layer, img: &Image) {
    let (stride, depth) = (l.row_bytes().unsigned_abs(), l.bit_depth());
    let bytes = l.buffer_mut();
    bytes.par_chunks_mut(stride).zip(img.px.par_chunks(img.w)).for_each(|(b, row)| for (x, p) in row.iter().enumerate() {
        let a = p[3];
        let v = if a > 1e-6 { [a, p[0] / a, p[1] / a, p[2] / a] } else { [0.0; 4] };
        for k in 0..4 { match depth {
            8 => b[x * 4 + k] = (v[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            16 => b[x * 8 + k * 2..][..2].copy_from_slice(&((v[k].clamp(0.0, 1.0) * 32768.0 + 0.5) as u16).to_ne_bytes()),
            _ => b[x * 16 + k * 4..][..4].copy_from_slice(&v[k].to_ne_bytes()),
        } }
    });
}

/// The chosen mask, flattened to points in output-resolution layer pixels.
fn guide(ps: &Ps, d: &InData, ctl: Ctl) -> Result<Vec<[f32; 2]>, Error> {
    let id = ps.get(ctl)?.as_path()?.path_id();
    if id == 0 { return Ok(vec![]) }
    let Some(o) = ae::pf::suites::PathQuery::new()?.checkout_path(d.effect_ref(), id, d.current_time(), d.time_step(), d.time_scale())? else { return Ok(vec![]) };
    let n = o.num_segments()?;
    let mut pts = Vec::new();
    for i in 0..n {
        let (a, b) = (o.vertex(i)?, o.vertex(i + 1)?);
        // Handles arrive as positions, not as offsets from their vertex.
        let c = [(a.x, a.y), (a.tan_out_x, a.tan_out_y), (b.tan_in_x, b.tan_in_y), (b.x, b.y)];
        for k in 0..=16 {
            if k == 0 && i > 0 { continue }
            let t = k as f64 / 16.0; let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let (x, y) = (0..4).fold((0.0, 0.0), |s, j| (s.0 + c[j].0 * w[j], s.1 + c[j].1 * w[j]));
            pts.push([x as f32, y as f32]); // already in preview-resolution pixels
        }
    }
    Ok(pts)
}

fn settings(ps: &Ps, d: &InData, k: f32) -> Result<Settings, Error> {
    use Ctl::*;
    let n = |id| num(ps, id); let pc = |id| Ok::<f32, Error>(num(ps, id)? / 100.0); let px = |id| Ok::<f32, Error>(num(ps, id)? * k);
    let center = ps.get(Center)?.as_point()?.value();
    // Until dust is given its own, it shares the grains' variety, fading, tumble and glitter.
    let own = on(ps, DustOwn)?; let dust = |mine, shared| pc(if own { mine } else { shared });
    let step = d.local_time_step().unsigned_abs() as f32 / d.time_scale().max(1) as f32;
    Ok(Settings {
        master: pc(Master)?, quality: pick(ps, Quality)?.clamp(1, 4) as u32 - 1, auto_size: on(ps, AutoSize)?,
        dust_size_vary: dust(DustVary, Vary)?, dust_life_vary: dust(DustLifeVary, LifeVary)?, dust_shrink: dust(DustShrink, Shrink)?, dust_tumble: dust(DustTumble, Tumble)?,
        dust_fade_in: dust(DustFadeIn, FadeIn)?, dust_fade: dust(DustFade, Fade)?, dust_glitter: dust(DustGlitter, Glitter)?, dust_glitter_rate: n(if own { DustGlitterRate } else { GlitterRate })?,
        fade_curve: pc(FadeCurve)?, fade_ease: pc(FadeEase)?, opacity: pc(Opacity)?, opacity_vary: pc(OpacityVary)?, dust_opacity: pc(DustOpacity)?, dust_opacity_vary: pc(DustOpacityVary)?,
        ember: pc(Ember)?, ember_size: px(EmberSize)?, ember_life: pc(EmberLife)?, ember_color: rgb(ps, EmberColor)?, ember_mix: pc(EmberMix)?, ember_glow: pc(EmberGlow)?, ember_blend: choice(ps, EmberBlend, &BLENDS)?,
        pic_mix: pc(PicMix)?, pic_size: pc(PicSize)?, dust_pic_mix: pc(DustPicMix)?, dust_pic_size: pc(DustPicSize)?,
        rim_blend: choice(ps, RimBlend, &BLENDS[..5])?, grain_rim_blend: choice(ps, GrainRimBlend, &BLENDS[..5])?, dust_rim_blend: choice(ps, DustRimBlend, &BLENDS[..5])?,
        path_curve: px(Curve)?, path_twist: pc(Twist)?, path_wave: px(PathWave)?, trail: pc(Trail)?, trail_len: n(TrailLen)?,
        shutter: n(Shutter)?, frame: if step > 0.0 { step.min(0.2) } else { 0.04 }, blur_steps: [1, 3, 6][(pick(ps, BlurSteps)? - 1).clamp(0, 2) as usize],
        shadow_on_grains: pick(ps, ShadowOn)? == 2, shadow_angle: radians(ps, ShadowAngle)?, round: pc(Round)?, stray: pc(Stray)?, stray_life: pc(StrayLife)?, stray_spread: pc(StraySpread)?, stray_opacity: pc(StrayOpacity)?, stray_size: pc(StraySize)?, stray_glow: pc(StrayGlow)?, cling: n(Cling)?, core: pc(Core)?, core_size: pc(CoreSize)?, nook: pc(Nook)?, nook_size: px(NookSize)?, nook_dist: px(NookDist)?, nook_angle: radians(ps, NookAngle)?,
        life: seconds(ps)?, life_vary: pc(LifeVary)?, seed: n(Seed)? as u32,
        time: d.current_time() as f32 / d.time_scale().max(1) as f32, three_d: pick(ps, Space)? == 1,
        order: choice(ps, Order, &ORDERS)?, angle: radians(ps, Angle)?, center: [center.0, center.1],
        raggedness: pc(Ragged)?, clump: px(Clump)?, detail: pc(Detail)?, explode: on(ps, Explode)?, blast: px(Blast)?,
        grain: choice(ps, Shape, &GRAINS)?, cell: px(Cell)?, density: pc(Density)?, size: pc(Size)?, size_vary: pc(Vary)?, shrink: pc(Shrink)?,
        fade_in: pc(FadeIn)?, fade: pc(Fade)?, tumble: pc(Tumble)?, glitter: pc(Glitter)?, glitter_rate: n(GlitterRate)?,
        tint: rgb(ps, Tint)?, tint_mix: pc(TintMix)?, blend: choice(ps, GrainBlend, &BLENDS)?,
        dust: pc(Dust)?, dust_grain: choice(ps, DustShape, &GRAINS)?, dust_size: px(DustSize)?, dust_life: pc(DustLife)?, dust_color: rgb(ps, DustColor)?,
        dust_mix: pc(DustMix)?, dust_glow: pc(DustGlow)?, dust_blend: choice(ps, DustBlend, &BLENDS)?,
        wind: [px(WindX)?, px(WindY)?, px(WindZ)?], gravity: px(Gravity)?, drag: n(Drag)?, burst: px(Burst)?,
        swirl: px(Swirl)?, swirl_scale: px(SwirlScale)?, swirl_rate: n(SwirlRate)?,
        wave: px(Wave)?, wave_scale: px(WaveScale)?, wave_rate: n(WaveRate)?, wave_detail: n(WaveDetail)? as u32, wave_drift: pc(WaveDrift)?, wave_size: pc(WaveSize)?, wave_fade: pc(WaveFade)?,
        path_pull: pc(Pull)?, path_speed: px(GuideSpeed)?, path_spread: px(Spread)?, path_from_start: pick(ps, Join)? == 1, path_in_turn: on(ps, InTurn)?,
        lens: px(Lens)?, depth: px(Depth)?, focus: px(Focus)?, defocus: px(Defocus)?, streak: pc(Streak)?,
        soft: pc(Soft)?, rim: pc(Rim)?, rim_width: pc(RimWidth)?, rim_color: rgb(ps, RimColor)?, char: pc(Char)?, afterglow: n(Afterglow)?, rim_only: on(ps, RimOnly)?,
        shadow: pc(Shadow)?, shadow_dist: px(ShadowDist)?, shadow_soft: px(ShadowSoft)?, shadow_color: rgb(ps, ShadowColor)?, contact: pc(Contact)?, contact_size: px(ContactSize)?,
        grains_only: on(ps, GrainsOnly)?,
    })
}

impl AdobePluginGlobal for Plugin {
    fn params_setup(&self, ps: &mut Ps, _: InData, _: OutData) -> Result<(), Error> {
        use Ctl::*;
        let base = Settings::default();
        let defaults: std::collections::HashMap<Ctl, f32> = numbers(&base).into_iter().collect();
        // Sliders take their starting value from the engine's defaults.
        let s = |ps: &mut Ps, id: Ctl, name: &str, valid: (f32, f32), shown: (f32, f32), prec: i16| slider(ps, id, name, valid, shown, defaults[&id] as f64, prec);
        let (pct, full) = ((0.0, 100.0), (0.0, 100.0)); let (far, near) = ((-20000.0, 20000.0), (-1000.0, 1000.0));
        menu(ps, Look, "Load a Look", &looks::NAMES)?;
        menu(ps, Material, "Load a Material", &looks::MATERIALS)?;
        ps.add_with_flags(Reroll, "Variation", ae::ButtonDef::setup(|f| { f.set_label("New Variation"); }), ae::ParamFlag::SUPERVISE, ae::ParamUIFlags::empty())?;
        slider(ps, Amount, "Scatter %", (0.0, 100.0), (0.0, 100.0), 0.0, 1)?;
        popup_at(ps, Motion, "Movement", &["Keeps Moving", "Tied to Scatter %", "Paced by the Wipe"], 3)?;
        s(ps, Life, "Lifetime (sec)", (0.05, 60.0), (0.1, 8.0), 2)?;
        s(ps, LifeVary, "Lifetime Variety %", (0.0, 95.0), (0.0, 95.0), 0)?;
        slider(ps, Longer, "Longevity %", (1.0, 1000.0), (1.0, 500.0), 100.0, 0)?;
        slider(ps, Seed, "Variation Number", (0.0, 100000.0), (0.0, 1000.0), 1.0, 0)?;
        popup(ps, Space, "Space", &["3D", "2D"])?;
        popup_at(ps, Quality, "Quality", &["Preview", "Normal", "High", "Best"], 4)?;
        s(ps, Master, "Overall Opacity %", pct, full, 0)?;
        ps.add_group(BreakA, BreakZ, "Break-up", false, |ps| {
            popup(ps, Order, "Order", &["Sweep", "Outward from Center", "Patches", "Scattered", "Bright to Dark", "Along Guide Mask", "Inward to Center"])?;
            ps.add(Angle, "Sweep Direction", ae::AngleDef::setup(|f| { f.set_default(0.0); }))?;
            ps.add(Center, "Center", ae::PointDef::setup(|f| { f.set_default((50.0, 50.0)); }))?;
            s(ps, Ragged, "Raggedness %", pct, full, 0)?;
            s(ps, Clump, "Patch Size", (1.0, 5000.0), (5.0, 600.0), 0)?;
            s(ps, Detail, "Patch Detail %", pct, full, 0)?;
            check(ps, Explode, "Explode")?;
            s(ps, Blast, "Explode Force", (0.0, 20000.0), (0.0, 2000.0), 0)
        })?;
        ps.add_group(GrainA, GrainZ, "Grains", false, |ps| {
            popup(ps, Shape, "Shape", &GRAIN_NAMES)?;
            ps.add(Sprite, "Picture Layer", ae::LayerDef::new())?;
            s(ps, PicMix, "Picture Color %", pct, full, 0)?;
            s(ps, PicSize, "Picture Size %", (1.0, 2000.0), (10.0, 400.0), 0)?;
            check(ps, AutoSize, "Fit Sizes to Layer")?;
            s(ps, Cell, "Grain Spacing", (1.0, 500.0), (1.0, 40.0), 1)?;
            s(ps, Density, "Density %", pct, full, 0)?;
            s(ps, Size, "Size %", (0.0, 5000.0), (10.0, 500.0), 0)?;
            s(ps, Vary, "Size Variety %", pct, full, 0)?;
            s(ps, Round, "Roundness %", pct, full, 0)?;
            s(ps, Shrink, "Shrink Away %", pct, full, 0)?;
            s(ps, Opacity, "Opacity %", pct, full, 0)?;
            s(ps, OpacityVary, "Opacity Variety %", pct, full, 0)?;
            s(ps, FadeIn, "Fade In %", pct, full, 0)?;
            s(ps, Fade, "Fade Away %", pct, full, 0)?;
            s(ps, FadeCurve, "Fade Curve", pct, full, 0)?;
            s(ps, FadeEase, "Fade Smoothness %", pct, full, 0)?;
            s(ps, Tumble, "Tumble %", (0.0, 2000.0), (0.0, 300.0), 0)?;
            s(ps, Glitter, "Glitter %", pct, full, 0)?;
            s(ps, GlitterRate, "Glitter Speed", (0.0, 100.0), (0.0, 30.0), 1)?;
            color(ps, Tint, "Grain Color", base.tint)?;
            s(ps, TintMix, "Grain Color Mix %", pct, full, 0)?;
            popup(ps, GrainBlend, "Grain Blend", &BLEND_NAMES)
        })?;
        ps.add_group(DustA, DustZ, "Fine Dust", false, |ps| {
            s(ps, Dust, "Dust Amount %", (0.0, 2000.0), (0.0, 500.0), 0)?;
            popup(ps, DustShape, "Dust Shape", &GRAIN_NAMES)?;
            ps.add(DustSprite, "Dust Picture Layer", ae::LayerDef::new())?;
            s(ps, DustPicMix, "Dust Picture Color %", pct, full, 0)?;
            s(ps, DustPicSize, "Dust Picture Size %", (1.0, 2000.0), (10.0, 400.0), 0)?;
            s(ps, DustSize, "Dust Size", (0.1, 500.0), (0.5, 30.0), 1)?;
            s(ps, DustLife, "Dust Lifetime %", (1.0, 500.0), (1.0, 300.0), 0)?;
            s(ps, DustOpacity, "Dust Opacity %", pct, full, 0)?;
            s(ps, DustOpacityVary, "Dust Opacity Variety %", pct, full, 0)?;
            check(ps, DustOwn, "Use Dust's Own Settings Below")?;
            s(ps, DustVary, "Dust Size Variety %", pct, full, 0)?;
            s(ps, DustLifeVary, "Dust Lifetime Variety %", (0.0, 95.0), (0.0, 95.0), 0)?;
            s(ps, DustShrink, "Dust Shrink Away %", pct, full, 0)?;
            s(ps, DustFadeIn, "Dust Fade In %", pct, full, 0)?;
            s(ps, DustFade, "Dust Fade Away %", pct, full, 0)?;
            s(ps, DustTumble, "Dust Tumble %", (0.0, 2000.0), (0.0, 300.0), 0)?;
            s(ps, DustGlitter, "Dust Glitter %", pct, full, 0)?;
            s(ps, DustGlitterRate, "Dust Glitter Speed", (0.0, 100.0), (0.0, 30.0), 1)?;
            color(ps, DustColor, "Dust Color", base.dust_color)?;
            s(ps, DustMix, "Dust Color Mix %", pct, full, 0)?;
            s(ps, DustGlow, "Dust Brightness %", (0.0, 2000.0), (0.0, 400.0), 0)?;
            popup(ps, DustBlend, "Dust Blend", &BLEND_NAMES)?;
            s(ps, Stray, "Stray Dust %", (0.0, 2000.0), (0.0, 300.0), 0)?;
            s(ps, StrayLife, "Stray Dust Lifetime %", (1.0, 500.0), (1.0, 200.0), 0)?;
            s(ps, StraySpread, "Stray Dust Spread %", (0.0, 1000.0), (0.0, 300.0), 0)?;
            s(ps, StrayOpacity, "Stray Dust Opacity %", pct, full, 0)?;
            s(ps, StraySize, "Stray Dust Size %", (1.0, 1000.0), (10.0, 300.0), 0)?;
            s(ps, StrayGlow, "Stray Dust Brightness %", (0.0, 2000.0), (0.0, 200.0), 0)
        })?;
        ps.add_group(EmberA, EmberZ, "Embers", true, |ps| {
            s(ps, Ember, "Ember Amount %", (0.0, 2000.0), (0.0, 300.0), 0)?;
            s(ps, EmberSize, "Ember Size", (0.1, 500.0), (0.5, 30.0), 1)?;
            s(ps, EmberLife, "Ember Lifetime %", (5.0, 500.0), (10.0, 300.0), 0)?;
            color(ps, EmberColor, "Ember Color", base.ember_color)?;
            s(ps, EmberMix, "Ember Color Mix %", pct, full, 0)?;
            s(ps, EmberGlow, "Ember Brightness %", (0.0, 2000.0), (0.0, 400.0), 0)?;
            popup_at(ps, EmberBlend, "Ember Blend", &BLEND_NAMES, 2)
        })?;
        ps.add_group(ForceA, ForceZ, "Forces", false, |ps| {
            menu(ps, Heading, "Set Direction", &HEADINGS)?;
            s(ps, Cling, "Slow Start (sec)", (0.0, 20.0), (0.0, 2.0), 2)?;
            s(ps, WindX, "Wind Sideways", far, near, 0)?;
            s(ps, WindY, "Wind Vertical", far, near, 0)?;
            s(ps, WindZ, "Wind Toward Viewer", far, near, 0)?;
            s(ps, Gravity, "Fall", far, near, 0)?;
            s(ps, Drag, "Air Resistance", (0.0, 20.0), (0.0, 5.0), 2)?;
            s(ps, Burst, "Burst", (0.0, 20000.0), (0.0, 1000.0), 0)?;
            s(ps, Swirl, "Swirl", (0.0, 20000.0), (0.0, 400.0), 0)?;
            s(ps, SwirlScale, "Swirl Size", (1.0, 10000.0), (20.0, 800.0), 0)?;
            s(ps, SwirlRate, "Swirl Speed", (0.0, 50.0), (0.0, 3.0), 2)
        })?;
        ps.add_group(WaveA, WaveZ, "Air Waves", true, |ps| {
            s(ps, Wave, "Wave Strength", (0.0, 20000.0), (0.0, 400.0), 0)?;
            s(ps, WaveScale, "Wave Size", (1.0, 20000.0), (50.0, 1500.0), 0)?;
            s(ps, WaveRate, "Wave Speed", (0.0, 50.0), (0.0, 3.0), 2)?;
            s(ps, WaveDetail, "Wave Detail", (1.0, 5.0), (1.0, 5.0), 0)?;
            s(ps, WaveDrift, "Drift with Wind %", (0.0, 1000.0), full, 0)?;
            s(ps, WaveSize, "Change Size %", pct, full, 0)?;
            s(ps, WaveFade, "Change Opacity %", pct, full, 0)
        })?;
        ps.add_group(GuideA, GuideZ, "Guide Mask", true, |ps| {
            ps.add(Guide, "Mask", ae::PathDef::new())?;
            ps.add(Guide2, "Second Mask", ae::PathDef::new())?;
            check(ps, InTurn, "One After the Other")?;
            popup(ps, Join, "Join Path", &["At Its Start", "At Nearest Point"])?;
            s(ps, Pull, "Follow Mask %", pct, full, 0)?;
            s(ps, GuideSpeed, "Path Speed", far, (0.0, 3000.0), 0)?;
            s(ps, Spread, "Path Spread", (0.0, 10000.0), (0.0, 400.0), 0)?;
            s(ps, Curve, "Path Sway", (0.0, 10000.0), (0.0, 300.0), 0)?;
            s(ps, Twist, "Path Twist %", (-2000.0, 2000.0), (-300.0, 300.0), 0)?;
            s(ps, PathWave, "Sway and Twist Length", (10.0, 20000.0), (50.0, 3000.0), 0)
        })?;
        ps.add_group(RimA, RimZ, "Edge", true, |ps| {
            s(ps, Soft, "Edge Softness %", pct, (0.0, 60.0), 1)?;
            s(ps, Rim, "Edge Glow %", (0.0, 2000.0), (0.0, 400.0), 0)?;
            s(ps, RimWidth, "Edge Width", (0.1, 100.0), (0.5, 30.0), 1)?;
            color(ps, RimColor, "Edge Color", base.rim_color)?;
            s(ps, Char, "Scorch %", pct, full, 0)?;
            s(ps, Afterglow, "Afterglow (sec)", (0.0, 30.0), (0.0, 3.0), 2)?;
            for (id, name) in [(RimBlend, "Edge Blend"), (GrainRimBlend, "Edge Blend on Grains"), (DustRimBlend, "Edge Blend on Dust")] { popup_at(ps, id, name, &BLEND_NAMES[..5], 2)? }
            check(ps, RimOnly, "Show Edge Only")
        })?;
        ps.add_group(ShadeA, ShadeZ, "Shading", true, |ps| {
            s(ps, Shadow, "Shadow %", pct, full, 0)?;
            popup(ps, ShadowOn, "Shadow Falls On", &["Everything", "Other Pieces Only"])?;
            s(ps, ShadowDist, "Shadow Distance", (-1000.0, 1000.0), (0.0, 60.0), 0)?;
            angle(ps, ShadowAngle, "Shadow Direction", 45.0)?;
            s(ps, ShadowSoft, "Shadow Softness", (0.0, 200.0), (0.0, 40.0), 0)?;
            color(ps, ShadowColor, "Shadow Color", base.shadow_color)?;
            s(ps, Contact, "Contact Shading %", pct, full, 0)?;
            s(ps, ContactSize, "Contact Size", (0.0, 500.0), (0.0, 60.0), 0)?;
            s(ps, Core, "Center Shading %", pct, full, 0)?;
            s(ps, CoreSize, "Center Shading Size %", (1.0, 300.0), (10.0, 150.0), 0)?;
            s(ps, Nook, "Side Shading %", pct, full, 0)?;
            s(ps, NookSize, "Side Shading Size", (0.0, 500.0), (0.0, 60.0), 0)?;
            s(ps, NookDist, "Side Shading Distance", (0.0, 1000.0), (0.0, 60.0), 0)?;
            angle(ps, NookAngle, "Side Shading Direction", 45.0)
        })?;
        ps.add_group(LensA, LensZ, "Depth and Lens", true, |ps| {
            s(ps, Lens, "View Distance", (50.0, 50000.0), (200.0, 4000.0), 0)?;
            s(ps, Depth, "Depth Scatter", (0.0, 20000.0), (0.0, 2000.0), 0)?;
            s(ps, Focus, "Focus Depth", far, near, 0)?;
            s(ps, Defocus, "Defocus", (0.0, 1000.0), (0.0, 100.0), 1)?;
            s(ps, Streak, "Motion Blur %", (0.0, 1000.0), (0.0, 300.0), 0)?;
            slider(ps, Shutter, "Shutter Angle", (0.0, 720.0), (0.0, 720.0), 180.0, 0)?;
            check(ps, CompShutter, "Use Composition's Shutter")?;
            popup(ps, BlurSteps, "Blur Quality", &["Fast", "Normal", "High"])?;
            s(ps, Trail, "Trails %", pct, full, 0)?;
            s(ps, TrailLen, "Trail Length (sec)", (0.0, 10.0), (0.0, 2.0), 2)
        })?;
        ps.add_group(OutA, OutZ, "Output", true, |ps| {
            ps.add(Backdrop, "Backdrop Layer", ae::LayerDef::new())?;
            check(ps, GrainsOnly, "Show Grains Only")?;
            slider(ps, Overflow, "Room Around Layer", (0.0, 8000.0), (0.0, 4000.0), 2000.0, 0)?;
            popup(ps, Device, "Render With", &["Graphics Card", "Processor"])
        })
    }

    fn handle_command(&self, cmd: ae::Command, d: InData, mut out: OutData, ps: &mut Ps) -> Result<(), Error> {
        let (kx, ky) = (f32::from(d.downsample_x()), f32::from(d.downsample_y()));
        match cmd {
            // Needed to ask where the backdrop is; done once, before any rendering.
            ae::Command::GlobalSetup => { let _ = plugin_id(); }
            ae::Command::About => out.set_return_msg(&format!("Scatterfall 0.5\rTurns a layer into drifting 2D or 3D grains.\r{}", gpu::name().map_or("No suitable graphics card found: using the processor.".into(), |n| format!("Graphics card: {n}")))),
            ae::Command::UserChangedParam { param_index } if Some(param_index as usize) == ps.index(Ctl::Look) => {
                let n = pick(ps, Ctl::Look)?;
                if n > 1 { apply_look(ps, &looks::get(n as usize - 2))? }
            }
            ae::Command::UserChangedParam { param_index } if Some(param_index as usize) == ps.index(Ctl::Material) => {
                let n = pick(ps, Ctl::Material)?; if n > 1 { apply_material(ps, &looks::material(n as usize - 2))? }
            }
            ae::Command::UserChangedParam { param_index } if Some(param_index as usize) == ps.index(Ctl::Heading) => {
                let n = pick(ps, Ctl::Heading)?; if n > 1 { apply_heading(ps, n as usize - 2)? }
            }
            ae::Command::UserChangedParam { param_index } if Some(param_index as usize) == ps.index(Ctl::Reroll) => {
                let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.subsec_nanos() / 100);
                let mut p = ps.get_mut(Ctl::Seed)?; p.as_float_slider_mut()?.set_value((t % 100_000) as f64); p.set_value_changed();
            }
            ae::Command::SmartPreRender { mut extra } => {
                let mut req = extra.output_request();
                let want = ae::Rect::from(req.rect);
                // Grains can come from anywhere, so always ask for the whole layer.
                req.rect = ae::Rect { left: -30000, top: -30000, right: 30000, bottom: 30000 }.into();
                let cb = extra.callbacks();
                let r = ae::Rect::from(cb.checkout_layer(0, 0, &req, d.current_time(), d.time_step(), d.time_scale())?.result_rect);
                let mut back_src = [0, 0]; let mut has_back = false;
                for (ctl, id) in [(Ctl::Sprite, 1), (Ctl::DustSprite, 2), (Ctl::Backdrop, 3)] {
                    let Some(i) = ps.index(ctl) else { continue };
                    let r = ae::Rect::from(cb.checkout_layer(i as i32, id, &req, d.current_time(), d.time_step(), d.time_scale())?.result_rect);
                    if id == 3 { back_src = [r.left, r.top]; has_back = r.right > r.left }
                }
                // If After Effects can't say where the backdrop is, it goes corner to corner with this layer.
                let back = if has_back { backdrop_at(ps, &d).ok().flatten() } else { None }.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                let shutter = if on(ps, Ctl::CompShutter)? { comp_shutter(&d).ok() } else { None };
                // Neither is one of our controls, so tell After Effects that saved frames depend on them. It expects this every time.
                let [a, b, c, e, f, g] = back; cb.guid_mix_in_ptr(&[a, b, c, e, f, g, shutter.unwrap_or(-1.0) as f64])?;
                let m = num(ps, Ctl::Overflow)?; let (mx, my) = ((m * kx).ceil() as i32, (m * ky).ceil() as i32);
                let max = if r.right > r.left && r.bottom > r.top {
                    ae::Rect { left: r.left - mx, top: r.top - my, right: r.right + mx, bottom: r.bottom + my }
                } else { ae::Rect { left: 0, top: 0, right: 0, bottom: 0 } };
                let mut res = ae::Rect { left: want.left.max(max.left), top: want.top.max(max.top), right: want.right.min(max.right), bottom: want.bottom.min(max.bottom) };
                if res.right <= res.left || res.bottom <= res.top { res = ae::Rect { left: 0, top: 0, right: 0, bottom: 0 } }
                let pace = pace(ps, &d)?;
                extra.set_pre_render_data(Layout { src: [r.left, r.top], out: [res.left, res.top], back_src, back, shutter, pace, clock: clock(ps, &d, pace)? });
                extra.set_result_rect(res);
                extra.set_max_result_rect(max);
            }
            ae::Command::SmartRender { extra } => {
                let cb = extra.callbacks();
                // After Effects insists on an input checkout before the output one.
                let src = cb.checkout_layer_pixels(0)?;
                let Some(mut dst) = cb.checkout_output()? else { return Ok(()) };
                let (w, h) = (dst.width(), dst.height());
                if w == 0 || h == 0 { return Ok(()) }
                if let (Some(src), Some(l)) = (src, extra.pre_render_data::<Layout>()) {
                    let mut set = settings(ps, &d, kx)?; if let Some(v) = l.shutter { set.shutter = v } set.time *= l.pace; set.frame *= l.pace;
                    let pic = |id| Ok::<_, Error>(cb.checkout_layer_pixels(id).ok().flatten().filter(|i| i.width() > 0 && i.height() > 0));
                    let (wants, dust_wants) = (set.grain == Grain::Sprite, set.dust_grain == Grain::Sprite);
                    // Dust without a picture of its own uses the grains'.
                    let dust_sprite = if dust_wants { pic(2)? } else { None };
                    let sprite = if wants || dust_wants && dust_sprite.is_none() { pic(1)? } else { None };
                    let back = pic(3)?;
                    let paths = [guide(ps, &d, Ctl::Guide)?, guide(ps, &d, Ctl::Guide2)?];
                    let fr = Frame { src_origin: l.src, out_origin: l.out, layer: [d.width() as f32 * kx, d.height() as f32 * ky] };
                    // Pictures, plus the grains with their working copies. Nothing below asks After Effects for more.
                    let area = |l: &ae::Layer| (l.width() * l.height()) as f64;
                    let cell = set.cell * if set.auto_size { fr.layer[0].hypot(fr.layer[1]) / 2203.0 } else { 1.0 };
                    let grains = area(&src) / (cell.max(1.0) as f64).powi(2) * (set.density + set.dust + set.ember + set.stray) as f64;
                    let extra = if set.trail > 0.0 { 4 + 4 * set.quality } else { 0 } + if set.streak > 0.0 { set.blur_steps - 1 } else { 0 };
                    let pics = [&sprite, &dust_sprite, &back].into_iter().flatten().map(area).sum::<f64>() + if back.is_some() { 2.0 * (w * h) as f64 } else { 0.0 };
                    let need = 16.0 * (area(&src) + (w * h) as f64 + pics) + (800.0 + 320.0 * extra as f64) * grains;
                    let Some(_room) = room::Room::take(need as u64) else { return Err(Error::OutOfMemory) };
                    let (src, sprite, dust_sprite) = (read(&src), sprite.map(|l| read(&l)), dust_sprite.map(|l| read(&l)));
                    let back = back.map(|b| lay_under(&read(&b), l, (kx, ky), w, h));
                    let pics = Pics { grain: sprite.as_ref(), dust: dust_sprite.as_ref().or(sprite.as_ref()), back: back.as_ref() };
                    write(&mut dst, &render_with(pick(ps, Ctl::Device)? == 1, &src, pics, &paths, &l.clock, &set, fr, w, h));
                } else {
                    write(&mut dst, &Image::new(w, h));
                }
                cb.checkin_layer_pixels(0)?;
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wipe_speed_is_right() {
        let v: Vec<(f64, f64)> = (0..=160).map(|i| { let t = i as f64 / 160.0 * 1.6; (t, ((t - 0.2) / 1.2).clamp(0.0, 1.0)) }).collect();
        assert!((wipe_speed(&v).unwrap() - 1.0 / 1.2).abs() < 0.01);
        assert!(wipe_speed(&[(0.0, 0.4), (1.0, 0.4)]).is_none());
    }
    #[test] fn backdrop_lines_up() {
        // This layer: twice as large, moved by 10, 20. The backdrop: a quarter turn, moved by 100, 0.
        let m = between([2.0, 0.0, 0.0, 2.0, 10.0, 20.0], [0.0, 1.0, -1.0, 0.0, 100.0, 0.0]).unwrap();
        // Layer point 5, 5 sits at 20, 30 in the composition; on the backdrop that is 30, 80.
        assert!((m[0] * 5.0 + m[2] * 5.0 + m[4] - 30.0).abs() < 1e-9 && (m[1] * 5.0 + m[3] * 5.0 + m[5] - 80.0).abs() < 1e-9);
        let mut b = Image::new(4, 3); for (i, p) in b.px.iter_mut().enumerate() { *p = [i as f32, 0.0, 0.0, 1.0] }
        let l = Layout { src: [0; 2], out: [-1, -2], back_src: [0; 2], back: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], shutter: None, pace: 1.0, clock: Clock::Amount(0.0) };
        let o = lay_under(&b, &l, (1.0, 1.0), 6, 6);
        assert!(o.px[2 * 6 + 1] == b.px[0] && o.px[4 * 6 + 4] == b.px[11] && o.px[0] == [0.0; 4]);
    }
}

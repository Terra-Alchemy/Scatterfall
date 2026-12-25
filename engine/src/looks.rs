//! Starting looks, tuned at 1920x1080.
use crate::{Blend, Grain, Order, Settings};

pub const NAMES: [&str; 24] = ["Gold drift", "Fine dust", "Blast", "Burning paper", "Hot smoke", "Neon rush", "Path stream", "Ember lift", "Shard burst", "Soft mist", "Static fall", "Pixel drift",
    "Crumble", "Burst apart", "Ring out", "Torn away", "Ash fall", "Neon dive", "Molten edge",
    "Comet trails", "Flow field", "Pulled in", "Loose threads", "Spark shower"];

/// What the pieces are made of, leaving how they break up and move alone.
pub const MATERIALS: [&str; 7] = ["Mixed Pieces", "Powder", "Flakes", "Grit", "Fragments", "Sparks", "Threads"];
pub fn material(i: usize) -> Settings {
    let d = Settings { cell: 7.0, density: 0.4, size: 1.35, size_vary: 0.65, shrink: 0.15, tumble: 0.3, dust: 3.0, dust_size: 3.4, dust_grain: Grain::Chunk, ..Settings::default() };
    let s = match i {
        0 => d,
        1 => Settings { density: 0.0, dust: 5.0, dust_size: 2.0, dust_grain: Grain::Disc, ..d },
        2 => Settings { cell: 6.0, density: 0.35, size: 1.2, tumble: 1.4, size_vary: 0.8, dust: 1.5, dust_size: 2.4, ..d },
        3 => Settings { cell: 4.0, density: 0.9, size: 0.75, size_vary: 0.35, dust: 1.5, dust_size: 1.8, grain: Grain::Pixel, ..d },
        4 => Settings { cell: 13.0, density: 0.8, size: 1.3, size_vary: 0.5, tumble: 0.7, grain: Grain::Shard, dust: 1.5, dust_size: 3.0, ..d },
        5 => Settings { density: 0.15, dust: 1.5, dust_size: 2.0, ember: 1.6, ember_size: 2.8, ember_glow: 1.8, ..d },
        _ => Settings { cell: 7.0, density: 0.6, size: 2.6, size_vary: 0.5, tumble: 0.4, grain: Grain::Line, dust: 1.2, dust_size: 5.0, dust_grain: Grain::Line, ..d },
    };
    same_dust(s)
}
/// Dust starts with the same variety, fading and glitter as the grains.
fn same_dust(s: Settings) -> Settings {
    Settings { dust_size_vary: s.size_vary, dust_life_vary: s.life_vary, dust_shrink: s.shrink, dust_tumble: s.tumble, dust_fade_in: s.fade_in, dust_fade: s.fade, dust_glitter: s.glitter, dust_glitter_rate: s.glitter_rate, ..s }
}

/// A solid edge of dust that holds for a moment, then breaks into a loose cloud drifting off.
fn crumble(s: Settings) -> Settings {
    Settings { cling: 0.1, burst: 330.0, wind: [330.0, 20.0, 0.0], drag: 2.0, cell: 6.0, density: 0.85, size: 1.25, size_vary: 0.68, life: 2.6, life_vary: 0.95, soft: 0.02, raggedness: 0.05, clump: 60.0, detail: 1.0,
        dust: 14.0, dust_size: 4.6, dust_life: 0.045, dust_life_vary: 0.7, dust_size_vary: 0.4, dust_glow: 0.95, round: 0.35, stray: 4.0, ..s }
}

pub fn get(i: usize) -> Settings {
    let d = Settings::default();
    let still = Settings { wind: [0.0; 3], burst: 0.0, swirl: 0.0, wave: 0.0, ..d.clone() };
    // Mixed round pieces in a haze of fine dust that hangs near where it broke off.
    let pebbles = Settings { raggedness: 0.035, clump: 45.0, detail: 0.8, soft: 0.045, cell: 7.0, density: 0.4, size: 1.35, size_vary: 0.65, shrink: 0.15, tumble: 0.05, life: 3.8, life_vary: 0.85, fade: 0.3,
        dust: 3.0, dust_size: 3.4, dust_grain: Grain::Chunk, dust_life: 0.32, wind: [18.0, -8.0, 0.0], drag: 1.7, burst: 150.0, swirl: 10.0, swirl_scale: 90.0, wave: 12.0, ..d.clone() };
    // Its dust lives by its own rules.
    if i == 12 { return crumble(same_dust(pebbles)) }
    same_dust(match i {
        0 => Settings { order: Order::Patches, clump: 210.0, detail: 0.35, soft: 0.05, cell: 4.0, size: 1.75, size_vary: 0.7, life: 3.0, life_vary: 0.35, shrink: 0.25, fade: 0.3, tumble: 0.6,
            dust: 2.2, dust_size: 2.8, dust_life: 1.3, wind: [420.0, -330.0, 160.0], drag: 0.25, burst: 35.0, swirl: 32.0, swirl_scale: 70.0,
            wave: 75.0, wave_scale: 330.0, depth: 260.0, defocus: 10.0, glitter: 0.35, rim: 0.5, rim_width: 0.04, rim_color: [1.0, 0.72, 0.25], ..d },
        1 => Settings { raggedness: 0.45, clump: 130.0, soft: 0.06, grain: Grain::Disc, cell: 2.5, size: 1.3, size_vary: 0.7, life: 2.2, dust: 1.0, dust_size: 1.6,
            wind: [330.0, -150.0, 120.0], swirl: 60.0, wave: 90.0, depth: 220.0, defocus: 9.0, ..d },
        2 => Settings { explode: true, blast: 620.0, soft: 0.3, clump: 60.0, cell: 6.0, size: 1.7, size_vary: 0.9, life: 2.4, life_vary: 0.6, drag: 1.5, dust: 2.0, dust_size: 2.4,
            burst: 60.0, swirl: 14.0, wave: 20.0, wind: [0.0; 3], gravity: 40.0, depth: 300.0, defocus: 8.0, streak: 0.8, ..d },
        3 => Settings { order: Order::Patches, clump: 150.0, detail: 0.8, soft: 0.012, cell: 5.0, density: 0.35, size: 0.9, size_vary: 0.9, life: 2.2, tint: [0.07, 0.05, 0.04], tint_mix: 0.85,
            dust: 0.8, dust_grain: Grain::Disc, dust_size: 3.0, dust_life: 1.3, dust_color: [1.0, 0.32, 0.08], dust_mix: 1.0, dust_glow: 1.8, dust_blend: Blend::Add,
            wind: [300.0, -170.0, 60.0], burst: 45.0, swirl: 60.0, swirl_scale: 90.0, wave: 60.0, glitter: 0.6, depth: 200.0, defocus: 9.0, streak: 0.5,
            rim: 1.3, rim_width: 0.075, rim_color: [1.0, 0.36, 0.04], char: 0.75, ..d },
        4 => Settings { order: Order::Patches, clump: 180.0, soft: 0.05, grain: Grain::Shard, cell: 9.0, density: 0.5, size: 1.2, life: 2.0, wind: [-90.0, 210.0, 60.0], burst: 40.0, swirl: 45.0, wave: 70.0, wave_scale: 260.0,
            tint: [1.0, 0.7, 0.12], tint_mix: 0.5, dust: 2.5, dust_grain: Grain::Mist, dust_size: 16.0, dust_life: 1.1, dust_color: [1.0, 0.42, 0.2], dust_mix: 1.0, dust_glow: 0.9,
            depth: 800.0, defocus: 45.0, fade: 0.8, rim: 1.2, rim_width: 0.08, rim_color: [1.0, 0.6, 0.1], ..d },
        5 => Settings { order: Order::Patches, clump: 170.0, soft: 0.03, grain: Grain::Disc, cell: 6.0, size: 1.1, life: 1.9, wind: [-40.0, 170.0, 520.0], drag: 0.1, burst: 25.0, swirl: 25.0, wave: 45.0,
            tint: [1.0, 0.16, 0.3], tint_mix: 0.9, dust: 0.9, dust_size: 5.0, dust_color: [0.2, 0.62, 1.0], dust_mix: 1.0, streak: 1.6, depth: 700.0, defocus: 5.0, rim: 1.4, rim_width: 0.04, rim_color: [1.0, 0.3, 0.05], ..d },
        6 => Settings { order: Order::Patches, clump: 200.0, soft: 0.05, cell: 5.0, life: 3.0, life_vary: 0.3, size: 1.6, tumble: 0.6, path_pull: 1.0, path_speed: 520.0, path_spread: 34.0, path_from_start: true, swirl: 14.0, wave: 0.0,
            burst: 0.0, wind: [0.0; 3], fade: 0.25, dust: 2.4, dust_size: 2.6, glitter: 0.3, ..d },
        7 => Settings { order: Order::Scattered, raggedness: 0.55, soft: 0.08, grain: Grain::Disc, cell: 3.0, life: 2.4, wind: [40.0, -290.0, 60.0], burst: 25.0, swirl: 80.0, wave: 90.0, blend: Blend::Add,
            dust: 0.5, dust_size: 2.6, dust_mix: 0.9, dust_glow: 1.8, dust_blend: Blend::Add, glitter: 0.6, rim: 0.7, ..d },
        8 => Settings { order: Order::Radial, raggedness: 0.4, blast: 0.0, grain: Grain::Shard, cell: 14.0, size: 1.3, life: 1.8, burst: 330.0, gravity: 420.0, wind: [0.0, 0.0, 120.0], swirl: 10.0, wave: 0.0,
            dust: 1.5, dust_size: 2.5, defocus: 10.0, tumble: 1.6, shadow: 0.4, ..d },
        9 => Settings { soft: 0.2, raggedness: 0.6, clump: 200.0, grain: Grain::Mist, cell: 6.0, size: 5.0, size_vary: 0.5, shrink: 0.0, fade: 1.0, life: 2.4, dust: 0.0, wind: [130.0, -60.0, 30.0], swirl: 70.0, wave: 130.0, ..d },
        10 => Settings { order: Order::Scattered, raggedness: 0.4, grain: Grain::Pixel, cell: 5.0, size_vary: 0.2, life: 1.5, gravity: 620.0, dust: 0.3, tumble: 0.3, ..still },
        11 => Settings { three_d: false, grain: Grain::Pixel, cell: 9.0, size_vary: 0.3, tumble: 0.0, life: 1.7, dust: 0.0, swirl: 35.0, wave: 40.0, ..d },
        13 => Settings { explode: true, blast: 560.0, drag: 2.6, burst: 50.0, life: 4.6, life_vary: 0.85, shrink: 0.1, fade: 0.15, cell: 8.0, density: 0.42, size: 1.5, size_vary: 0.5, dust: 2.2, dust_size: 3.6, dust_life: 0.3, ..pebbles },
        14 => Settings { order: Order::Radial, raggedness: 0.05, soft: 0.09, dust: 4.0, dust_life: 0.4, blast: 1000.0, burst: 150.0, life: 4.2, life_vary: 0.85, size: 1.45, size_vary: 0.55, ..pebbles },
        15 => Settings { order: Order::Patches, clump: 140.0, detail: 0.65, soft: 0.012, wind: [760.0, -520.0, 200.0], drag: 0.3, burst: 50.0, wave: 45.0, size: 1.5, size_vary: 0.55, dust_life: 0.45, ..pebbles },
        16 => Settings { order: Order::Patches, clump: 80.0, detail: 1.0, soft: 0.006, density: 0.0, dust: 3.0, dust_size: 2.6, dust_color: [0.85, 0.5, 0.12], dust_mix: 0.6, dust_glow: 0.95, dust_life: 0.42,
            wind: [-40.0, 230.0, 20.0], drag: 0.8, burst: 70.0, swirl: 12.0, glitter: 0.5, depth: 500.0, defocus: 5.0, ..pebbles },
        17 => Settings { order: Order::Patches, clump: 80.0, detail: 1.0, soft: 0.006, cell: 8.0, density: 0.2, size: 0.75, grain: Grain::Disc, tint: [1.0, 0.16, 0.3], tint_mix: 0.95, fade: 1.0, life: 2.6, dust: 0.8, dust_size: 4.0,
            dust_color: [0.2, 0.62, 1.0], dust_mix: 1.0, dust_glow: 1.3, wind: [-30.0, 190.0, 760.0], drag: 0.0, burst: 25.0, depth: 700.0, defocus: 4.0, streak: 2.8, ..pebbles },
        18 => Settings { order: Order::Patches, clump: 165.0, detail: 0.6, soft: 0.05, density: 0.0, dust: 4.0, dust_size: 2.6, dust_life: 0.42, dust_glow: 0.85, wind: [620.0, -330.0, 40.0], drag: 0.3, burst: 60.0, wave: 40.0,
            rim: 1.4, rim_width: 0.16, afterglow: 0.8, rim_color: [1.0, 0.4, 0.02], ..pebbles },
        19 => Settings { grain: Grain::Disc, density: 0.12, size: 0.9, dust: 0.5, dust_size: 2.4, life: 2.6, wind: [520.0, -260.0, 160.0], drag: 0.4, burst: 60.0, swirl: 60.0, swirl_scale: 200.0, wave: 60.0, trail: 0.85, trail_len: 0.5, ..pebbles },
        20 => Settings { order: Order::Patches, clump: 160.0, detail: 0.6, density: 0.25, dust: 3.0, dust_size: 2.6, dust_life: 0.8, life: 3.0, wind: [60.0, -30.0, 0.0], drag: 0.5, burst: 15.0, swirl: 260.0, swirl_scale: 330.0, swirl_rate: 0.12, wave: 0.0, trail: 0.5, trail_len: 0.35, ..pebbles },
        21 => Settings { order: Order::Inward, raggedness: 0.08, soft: 0.06, blast: 2600.0, wind: [0.0; 3], burst: 60.0, drag: 0.9, life: 2.0, life_vary: 0.5, shrink: 0.7, dust: 2.5, ..pebbles },
        22 => Settings { grain: Grain::Line, dust_grain: Grain::Line, density: 0.7, size: 2.2, dust: 1.2, dust_size: 5.0, dust_life: 0.7, tumble: 0.5, wind: [150.0, 40.0, 40.0], burst: 90.0, ..pebbles },
        _ => Settings { order: Order::Patches, clump: 120.0, soft: 0.02, density: 0.1, dust: 1.0, ember: 1.5, ember_size: 2.6, ember_life: 0.6, ember_glow: 1.9, wind: [180.0, -360.0, 80.0], burst: 110.0, swirl: 60.0, trail: 0.6, trail_len: 0.18, rim: 1.0, rim_width: 0.06, rim_color: [1.0, 0.42, 0.05], glitter: 0.4, ..pebbles },
    })
}

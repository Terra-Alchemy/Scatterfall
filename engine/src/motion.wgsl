// Where each grain has drifted to: `place` in lib.rs, line by line. Change both together.
struct Params { f: array<vec4f, 12>, u: array<vec4u, 4> }
struct Seed { home: vec2f, secs: f32, kind: u32, r: vec4f }
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> seeds: array<Seed>;
@group(0) @binding(2) var<storage, read> misc: array<f32>;
@group(0) @binding(3) var<storage, read_write> out: array<f32>;
const PATHS = 0u;

fn ease1(t: f32) -> f32 { return t * t * t * (t * (t * 6.0 - 15.0) + 10.0); }
fn layer_seed(z: i32, s: u32) -> u32 { return s + (bitcast<u32>(z) ^ 0x5bd1u); }
fn noise2(p: vec2f, s: u32) -> f32 {
    let p0 = floor(p); let u = ease(p - p0); let i = i32(p0.x); let j = i32(p0.y);
    return mix(mix(rnd(i, j, s), rnd(i + 1, j, s), u.x), mix(rnd(i, j + 1, s), rnd(i + 1, j + 1, s), u.x), u.y);
}
fn noise(p: vec2f, z: f32, s: u32) -> f32 {
    let zi = floor(z); return mix(noise2(p, layer_seed(i32(zi), s)), noise2(p, layer_seed(i32(zi) + 1, s)), ease1(z - zi));
}
fn lean(i: i32, j: i32, q0: u32, q1: u32, w: f32, d: vec2f) -> f32 {
    let a = rnd(i, j, q0) * TAU; let b = rnd(i, j, q1) * TAU;
    return dot(mix(vec2f(cos(a), sin(a)), vec2f(cos(b), sin(b)), w), d);
}
fn slope(p: vec2f, z: f32, s: u32) -> f32 {
    let p0 = floor(p); let zi = floor(z); let f = p - p0; let w = ease1(z - zi); let i = i32(p0.x); let j = i32(p0.y);
    let q0 = layer_seed(i32(zi), s); let q1 = layer_seed(i32(zi) + 1, s); let u = ease(f);
    return mix(mix(lean(i, j, q0, q1, w, f), lean(i + 1, j, q0, q1, w, f - vec2f(1.0, 0.0)), u.x),
               mix(lean(i, j + 1, q0, q1, w, f - vec2f(0.0, 1.0)), lean(i + 1, j + 1, q0, q1, w, f - vec2f(1.0, 1.0)), u.x), u.y);
}
fn hills(p: vec2f, t: f32, s: u32, octaves: u32) -> f32 {
    var sum = 0.0; var amp = 1.0; var k = 1.0;
    for (var o = 0u; o < clamp(octaves, 1u, 5u); o++) { sum += amp * 1.3 * slope(p * k, t, s ^ (o * 9u)); amp *= 0.45; k *= 2.2; }
    return sum;
}
fn swirl(p: vec2f, t: f32, s: u32, n: u32) -> vec3f {
    let e = 0.08; let x = vec2f(e, 0.0); let y = vec2f(0.0, e);
    return vec3f((hills(p + y, t, s, n) - hills(p - y, t, s, n)) / (2.0 * e), -(hills(p + x, t, s, n) - hills(p - x, t, s, n)) / (2.0 * e), noise(p, t + 31.0, s) * 2.0 - 1.0);
}
// Past the end, carries on along the final direction.
fn path_at(l: vec2u, s: f32) -> vec2f {
    var i = 1u;
    while i < l.y - 1u && point(l.x + i).z < s { i++; }
    let a = point(l.x + i - 1u); let b = point(l.x + i);
    return a.xy + (b.xy - a.xy) * ((s - a.z) / max(b.z - a.z, 1e-6));
}

fn place(g: Seed, since: f32) -> vec3f {
    let p = g.home; let r = g.r; let cling = bitcast<f32>(P.u[0].z);
    var a = since; if cling > 0.0 && a > 0.0 { a = a * a / (a + cling * (0.4 + 1.2 * r.w)); }
    let dust = g.kind != 0u;
    let time = P.f[0].x; let k = P.f[0].y; let wind = P.f[1].xyz; let flags = P.u[2].x; let seed = P.u[0].x;
    var e = a; if k > 1e-3 { e = (1.0 - exp(-k * a)) / k; }
    let th = r.x * TAU; let way = vec2f(cos(th), sin(th)); let up = r.y * 2.0 - 1.0; let fl = sqrt(max(1.0 - up * up, 0.0));
    let loose = select(select(1.0, 1.5, dust), 1.9, g.kind == 2u) * select(1.0, 1.9 / 1.5 * bitcast<f32>(P.u[2].y), g.kind == 3u);
    let kick = P.f[0].z * (0.35 + r.z) * loose; let gust = select(select(0.7 + 0.6 * r.w, 0.55 + r.w, dust), 0.7 * r.w, g.kind == 3u);
    var q = vec3f(p + (wind.xy * gust + way * fl * kick) * e, (wind.z * gust + up * kick) * e);
    q.y += 0.5 * P.f[0].w * a * a;
    if (flags & 3u) != 0u {
        let d = p - P.f[2].xy; let l = max(length(d), 1.0);
        let v = P.f[2].z * select(0.3, 1.0, (flags & 1u) != 0u) * (0.78 + 0.35 * r.z * r.z + 0.18 * r.w) * select(1.0, 1.1, dust);
        var go = v * e; if v < 0.0 { go = -l * (1.0 - exp(v * e / l)); }
        q += vec3f(way * 0.2 + d / l, up * 0.4) * go;
    }
    let settle = 1.0 - exp(-2.5 * a);
    if P.f[4].z > 0.0 && P.u[3].x > 0u {
        let l = line_for(p); let run = P.f[4].w * gust * a * a / (a + 0.25);
        var off = way * sqrt(r.z) * P.f[5].x * settle; var on = vec2f(0.0);
        if (flags & 16u) != 0u {
            let st = point(l.x).xy; let d = max(distance(p, st), 1.0);
            if run < d { on = mix(p, st, run / d); } else { on = path_at(l, run - d); }
        } else {
            let u = nearest(l.x, l.y, p).x; on = path_at(l, u + run) + (p - path_at(l, u)) / (1.0 + 2.5 * a);
        }
        let w = min(P.f[4].z, 1.0); let curve = P.f[5].y; let twist = P.f[5].z;
        if curve != 0.0 || twist != 0.0 {
            let along = run / P.f[5].w * TAU; let u = nearest(l.x, l.y, on).x;
            let d = path_at(l, u + 2.0) - path_at(l, u - 2.0); let side = vec2f(-d.y, d.x) / max(length(d), 1e-4);
            if twist != 0.0 {
                let ph = th + along * twist; let far = sqrt(r.z) * P.f[5].x * settle;
                off = side * cos(ph) * far; q.z += sin(ph) * far * w;
            }
            off += side * sin(along + r.y * 1.2) * curve * settle;
        }
        q = vec3f(mix(q.xy, on + off, w), q.z);
    }
    q.z += (r.y - 0.5) * P.f[1].w * settle;
    if P.f[2].w != 0.0 { q += swirl(q.xy / P.f[3].x, (time + a * 0.3) * P.f[3].y, seed ^ 303u, 2u) * P.f[2].w * e * loose; }
    if P.f[3].z != 0.0 { q += swirl((q.xy - wind.xy * P.f[4].y) / P.f[3].w, time * P.f[4].x, seed ^ 911u, P.u[0].y) * P.f[3].z * settle; }
    return q;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x + P.u[0].w;
    if i >= P.u[1].x { return; }
    let g = seeds[i]; let n = P.u[1].y;
    // The moments wanted, in seconds before now.
    for (var m = 0u; m < n; m++) {
        let q = place(g, max(g.secs - P.f[6u + m / 4u][m % 4u], 0.0)); let k = (i * n + m) * 3u;
        out[k] = q.x; out[k + 1u] = q.y; out[k + 2u] = q.z;
    }
}

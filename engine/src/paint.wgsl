// The breaking edge and the grains, one 16 x 16 tile per workgroup. This is a line-by-line
// match of the processor version in lib.rs: change both together.
struct Params { f: array<vec4f, 12>, u: array<vec4u, 4> }
struct Splat { pos: vec2f, reach: f32, edge: f32, ua: vec2f, ea: f32, eb: f32, col: vec4f, home: vec2f, id: u32, flags: u32, c: vec4f }
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> src: array<vec4f>;
@group(0) @binding(2) var<storage, read> sprite: array<vec4f>;
@group(0) @binding(3) var<storage, read> splats: array<Splat>;
@group(0) @binding(4) var<storage, read> starts: array<u32>;
@group(0) @binding(5) var<storage, read> list: array<u32>;
// Chunk corner directions, then ages by release point, then guide path points (x, y, length so far).
@group(0) @binding(6) var<storage, read> misc: array<f32>;
@group(0) @binding(7) var<storage, read> back: array<vec4f>;
@group(0) @binding(8) var<storage, read_write> out: array<vec4f>;
const AGES = 3584u;
const BINS = 4096u;
const PATHS = 7681u;

fn corner(i: i32, j: i32, s: u32, d: vec2f) -> f32 { let a = rnd(i, j, s) * TAU; return cos(a) * d.x + sin(a) * d.y; }
fn torn(p: vec2f, s: u32) -> f32 {
    let r = 0.6 + f32(s & 15u) * 0.39; let sn = sin(r); let cs = cos(r);
    let q = vec2f(p.x * cs - p.y * sn, p.x * sn + p.y * cs);
    let q0 = floor(q); let f = q - q0; let i = i32(q0.x); let j = i32(q0.y); let u = ease(f);
    let a = mix(corner(i, j, s, f), corner(i + 1, j, s, f - vec2f(1.0, 0.0)), u.x);
    let b = mix(corner(i, j + 1, s, f - vec2f(0.0, 1.0)), corner(i + 1, j + 1, s, f - vec2f(1.0, 1.0)), u.x);
    return 1.4 * mix(a, b, u.y);
}
fn along(p: vec2f) -> f32 {
    if P.u[3].x == 0u { return 0.5; }
    let l = line_for(p); return nearest(l.x, l.y, p).x / point(l.x + l.y - 1u).z;
}
fn field(p: vec2f, c: vec4f) -> f32 {
    let rag = P.f[2].z; let clump = P.f[2].w; let det = P.f[3].x; let seed = P.u[1].z; let explode = (P.u[2].x & 1u) != 0u;
    var rough = 0.5;
    if rag > 0.0 || explode {
        let q = p / clump * 0.75;
        var n = torn(q, seed);
        if det > 0.0 { n += det * (0.5 * torn(q * 2.1, seed ^ 77u) + 0.27 * torn(q * 4.7, seed ^ 191u) + 0.16 * torn(q * 11.0, seed ^ 403u)); }
        rough = clamp(n * P.f[6].w + 0.51, 0.0, 1.0);
    }
    if explode { return rough * 0.05; }
    var base = 0.0;
    switch P.u[1].w {
        case 0u: { base = dot(p - P.f[1].xy, P.f[1].zw) / (2.0 * P.f[2].x) + 0.5; }
        case 1u: { base = distance(p, P.f[4].xy) / P.f[2].y; }
        case 3u: { base = rnd(i32(floor(p.x / P.f[3].y)), i32(floor(p.y / P.f[3].y)), seed ^ 5u); }
        case 4u: { base = 1.0 - (c.x * 0.2126 + c.y * 0.7152 + c.z * 0.0722) / max(c.w, 1e-4); }
        case 5u: { base = along(p); }
        case 6u: { base = 1.0 - distance(p, P.f[4].xy) / P.f[2].y; }
        default: {}
    }
    return clamp(clamp(base, 0.0, 1.0) * (1.0 - rag) + rough * rag, 0.0, 1.0);
}
fn secs_at(t: f32) -> f32 {
    if (P.u[2].x & 8u) == 0u { return (P.f[0].x - t) / 0.6 * P.f[3].z; }
    return misc[AGES + u32(ceil(clamp(t, 0.0, 1.0) * f32(BINS)))];
}
fn top3(c: vec4f) -> f32 { return min(max(c.x, max(c.y, c.z)), 1.0); }

fn lit_edge(c: vec3f, light: vec3f, color: vec3f, amount: f32) -> vec3f {
    let share = clamp(amount, 0.0, 1.0);
    switch P.u[2].w {
        case 1u: { return c + light; }
        case 2u: { return c + light * (1.0 - clamp(c, vec3f(0.0), vec3f(1.0))); }
        case 3u: { return c * mix(vec3f(1.0), color, share); }
        case 4u: { return mix(c, select(1.0 - 2.0 * (1.0 - c) * (1.0 - color), 2.0 * c * color, c <= vec3f(0.5)), share); }
        default: { return mix(c, color, share); }
    }
}
fn layer(x: u32, y: u32, under: vec4f) -> vec4f {
    var o = under;
    if (P.u[2].x & 4u) != 0u { return o; }
    let at = vec2f(f32(x), f32(y)) + P.f[7].zw + 0.5;
    let i = vec2i(vec2f(f32(x), f32(y)) + P.f[7].zw - P.f[7].xy);
    let sw = i32(P.u[0].z);
    if i.x < 0 || i.y < 0 || i.x >= sw || i.y >= i32(P.u[0].w) { return o; }
    let s0 = src[u32(i.y * sw + i.x)];
    if s0.w <= 0.0 { return o; }
    var rgb = s0.xyz; var pa = s0.w;
    let soft = P.f[0].z; let warm = P.f[0].w; let rim = P.f[4].z; let width = P.f[4].w; let glow = P.f[3].w; let clump = P.f[2].w; let seed = P.u[1].z;
    let f = field(at, s0); let d = f - P.f[0].y;
    var ember = 0.0;
    if glow > 0.0 && rim > 0.0 && d < soft {
        let t = secs_at((f + soft * 0.5) / (1.0 + soft));
        if t > 0.0 && t < glow {
            let left = 1.0 - t / glow;
            let n = 0.5 + 0.75 * torn(at / clump * 4.0, seed ^ 515u) + 0.3 * torn(at / clump * 11.0, seed ^ 519u);
            ember = min(t * 40.0, 1.0) * left * left * clamp(n * 2.2 - 0.35 * (2.0 - left), 0.0, 1.0) * min(rim, 1.5) * pa;
        }
    }
    if ember > 0.0 {
        let c = P.f[5].xyz * ember * 0.7 + P.f[6].xyz * ember * ember * ember * 0.4;
        let a = min(max(c.x, max(c.y, c.z)), 1.0); o = vec4f(o.xyz * (1.0 - a) + c, o.w + a * (1.0 - o.w));
    }
    if d <= 0.0 { return o; }
    let g = clamp(1.0 - d / width, 0.0, 1.0) * warm;
    let burn = P.f[5].w;
    if burn > 0.0 { rgb *= 1.0 - min(burn, 1.0) * clamp(1.0 - d / (width * 2.2), 0.0, 1.0) * warm; }
    if (P.u[2].x & 2u) != 0u { pa *= min(g * 1.6, 1.0); rgb = vec3f(0.0); }
    if rim > 0.0 && g > 0.0 && pa > 0.0 { let g2 = g * g; rgb = lit_edge(rgb / pa, (P.f[5].xyz * g2 + P.f[6].xyz * g2 * g2 * g2) * rim, P.f[5].xyz, g * rim) * pa; }
    let cov = min(d / soft, 1.0);
    o = o * (1.0 - pa * cov) + vec4f(rgb, pa) * cov;
    if rim > 0.0 && (g > 0.0 || ember > 0.0) { o.w = max(o.w, top3(o)); }
    return o;
}

fn src_at(p: vec2f) -> vec4f {
    let m = vec2f(f32(P.u[0].z - 1u), f32(P.u[0].w - 1u)); let q = clamp(p - 0.5, vec2f(0.0), m);
    let a = vec2u(q); let b = min(a + 1u, vec2u(P.u[0].z - 1u, P.u[0].w - 1u)); let f = q - vec2f(a); let w = P.u[0].z;
    return mix(mix(src[a.y * w + a.x], src[a.y * w + b.x], f.x), mix(src[b.y * w + a.x], src[b.y * w + b.x], f.x), f.y);
}
fn sprite_at(second: bool, uv: vec2f) -> vec4f {
    var size = P.u[1].xy; var first = 0u;
    if second { first = size.x * size.y; size = P.u[3].zw; }
    if size.x == 0u { return vec4f(-1.0); }
    let q = clamp(uv * vec2f(size) - 0.5, vec2f(0.0), vec2f(size - 1u));
    let a = vec2u(q); let b = min(a + 1u, size - 1u); let f = q - vec2f(a); let w = size.x;
    return mix(mix(sprite[first + a.y * w + a.x], sprite[first + a.y * w + b.x], f.x), mix(sprite[first + b.y * w + a.x], sprite[first + b.y * w + b.x], f.x), f.y);
}
fn ramp(dist: f32, edge: f32) -> f32 { return clamp(dist / (2.0 * edge) + 0.5, 0.0, 1.0); }

fn shape(kind: u32, u: f32, v: f32, ea: f32, eb: f32, edge: f32, id: u32) -> f32 {
    switch kind {
        case 0u: {
            var m = 3e38; let q = vec2f(u / ea, v / eb);
            for (var k = 0u; k < 7u; k++) {
                let h = hash(i32(k), 7, id); let t = (k * 256u + (h & 255u)) * 2u;
                m = min(m, 0.7 + f32((h >> 8u) & 255u) / 900.0 - dot(q, vec2f(misc[t], misc[t + 1u])));
            }
            return ramp(mix(m, 0.88 - length(q), P.f[8].y) * min(ea, eb), edge);
        }
        case 1u, 6u: { return ramp(ea - abs(u), edge) * ramp(eb - abs(v), edge); }
        case 2u: { return ramp((1.0 - length(vec2f(u / ea, v / eb))) * min(ea, eb), edge); }
        case 3u: { let a = u / ea; let b = v / eb; let q = max(1.0 - (a * a + b * b) / 2.2, 0.0); return q * q; }
        case 4u: { return ramp(min(min(eb - v, (v + eb) * 0.5 - abs(u) * eb / ea), v + eb), edge); }
        case 7u: {
            let q = vec2f(u / ea, v / eb); let m = 0.5 - max(q.y, max(dot(q, vec2f(0.8660254, -0.5)), dot(q, vec2f(-0.8660254, -0.5))));
            return ramp(m * min(ea, eb), edge);
        }
        case 8u: { let q = length(vec2f(u / ea, v / eb)); let c = min(q, 1.0); return ramp((1.0 - q) * min(ea, eb), edge) * (0.1 + 0.9 * c * c * c * c * c); }
        default: { let a = u / ea * 0.5 + 0.5; let b = v / eb * 0.5 + 0.5; return select(0.0, 1.0, a >= 0.0 && a < 1.0 && b >= 0.0 && b < 1.0); }
    }
}
fn blend(o: vec4f, p: Splat, q: vec2f) -> vec4f {
    let d = q + 0.5 - p.pos; let u = dot(d, p.ua); let v = d.y * p.ua.x - d.x * p.ua.y; let kind = p.flags & 15u;
    var cov = 0.0;
    if kind == 9u { cov = ramp(p.eb - abs(v), p.edge) * clamp(p.c.x - abs(u) + 0.5, 0.0, 1.0) * mix(p.home.x, p.home.y, clamp(u / p.c.x * 0.5 + 0.5, 0.0, 1.0)); }
    else { cov = shape(kind, u, v, p.ea, p.eb, p.edge, p.id); }
    if cov <= 0.0 { return o; }
    var tint = vec4f(1.0);
    if kind == 5u {
        let t = sprite_at(p.home.y > 0.5, vec2f(u / p.ea * 0.5 + 0.5, v / p.eb * 0.5 + 0.5));
        if t.w >= 0.0 { tint = vec4f(mix(vec3f(t.w), select(vec3f(0.0), t.xyz * p.col.w / max(p.col.xyz, vec3f(1e-9)), p.col.xyz > vec3f(1e-6)), p.home.x), t.w); }
    }
    if (p.flags & 256u) != 0u {
        let t = src_at(p.home + vec2f(u / p.ea, v / p.eb) * P.f[3].y * 0.5);
        tint = select(vec4f(1.0), min(t / max(p.c, vec4f(1e-9)), vec4f(3.0)), p.c > vec4f(0.004));
        tint.w = min(tint.w, 1.0 / p.c.w);
    }
    let a = min(p.col.w * tint.w * cov, 1.0);
    if (p.flags & 512u) != 0u { return vec4f(o.xyz * (1.0 - a), o.w); }
    let add = p.col.xyz * tint.xyz * cov; let under = o.w; var c = o.xyz;
    switch (p.flags >> 4u) & 15u {
        case 1u: { c += add; }
        case 2u: { c += add * (1.0 - clamp(c, vec3f(0.0), vec3f(1.0))); }
        case 3u: { c = c * (1.0 - a) + add * (1.0 - under) + add * c; }
        case 4u: { c = c * (1.0 - a) + add * (1.0 - under) + select(max(a * under - 2.0 * (under - c) * (a - add), vec3f(0.0)), 2.0 * add * c, 2.0 * c <= vec3f(under)); }
        case 5u: { c = min(add * under, c * a) + add * (1.0 - under) + c * (1.0 - a); }
        case 6u: { c = max(add * under, c * a) + add * (1.0 - under) + c * (1.0 - a); }
        default: { c = c * (1.0 - a) + add; }
    }
    var r = vec4f(c, under + a * (1.0 - under));
    if (p.flags & 1024u) != 0u { r.w = max(r.w, top3(r)); }
    return r;
}

@compute @workgroup_size(16, 16)
fn main(@builtin(workgroup_id) wg: vec3u, @builtin(local_invocation_id) l: vec3u) {
    let tile = wg.x + P.u[2].z; let tw = P.u[2].y;
    let x = (tile % tw) * 16u + l.x; let y = (tile / tw) * 16u + l.y;
    if x >= P.u[0].x || y >= P.u[0].y { return; }
    var under = vec4f(0.0); if (P.u[2].x & 32u) != 0u { under = back[y * P.u[0].x + x]; }
    var o = layer(x, y, under); let q = vec2f(f32(x), f32(y));
    let end = starts[tile + 1u];
    for (var e = starts[tile]; e < end; e++) {
        let k = list[e]; let pos = splats[k].pos; let reach = splats[k].reach;
        if all(q >= floor(pos - reach)) && all(q < ceil(pos + reach)) { o = blend(o, splats[k], q); }
    }
    out[y * P.u[0].x + x] = mix(under, o, clamp(P.f[8].x, 0.0, 1.0));
}

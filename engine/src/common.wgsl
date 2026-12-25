const TAU = 6.2831855;
fn hash(x: i32, y: i32, s: u32) -> u32 {
    var h = (bitcast<u32>(x) * 0x9E3779B1u) ^ (bitcast<u32>(y) * 0x85EBCA77u) ^ (s * 0xC2B2AE3Du);
    h ^= h >> 15u; h *= 0x2C1B3C6Du; h ^= h >> 12u; h *= 0x297A2D39u; return h ^ (h >> 15u);
}
fn rnd(x: i32, y: i32, s: u32) -> f32 { return f32(hash(x, y, s) >> 8u) / 16777216.0; }
fn ease(t: vec2f) -> vec2f { return t * t * t * (t * (t * 6.0 - 15.0) + 10.0); }
fn point(i: u32) -> vec3f { let k = PATHS + i * 3u; return vec3f(misc[k], misc[k + 1u], misc[k + 2u]); }
// (distance along the path, distance away from it)
fn nearest(first: u32, n: u32, q: vec2f) -> vec2f {
    var best = vec2f(3e38, 0.0);
    for (var i = first + 1u; i < first + n; i++) {
        let a = point(i - 1u); let b = point(i); let d = b.xy - a.xy; let l2 = max(dot(d, d), 1e-6);
        let t = clamp(dot(q - a.xy, d) / l2, 0.0, 1.0); let e = a.xy + d * t - q; let r = dot(e, e);
        if r < best.x { best = vec2f(r, a.z + sqrt(l2) * t); }
    }
    return vec2f(best.y, sqrt(best.x));
}
// (first point, how many) of the guide path this place belongs to
fn line_for(p: vec2f) -> vec2u {
    let n0 = P.u[3].x; let n1 = P.u[3].y; let a = vec2u(0u, n0);
    if n1 == 0u { return a; }
    var fa = 0.0; var fb = 0.0;
    if (P.u[2].x & 16u) != 0u { fa = distance(point(0u).xy, p); fb = distance(point(n0).xy, p); }
    else { fa = nearest(0u, n0, p).y; fb = nearest(n0, n1, p).y; }
    if fa <= fb { return a; }
    return vec2u(n0, n1);
}

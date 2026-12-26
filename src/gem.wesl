// A cut stone. Every facet looks up a small painted "light box" twice: once for the light its
// surface mirrors, and once for the light that comes back from the facets behind it.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::{get_tag, get_world_from_local},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Gem {
    /// Body color, and how strongly a light burns inside.
    color: vec4<f32>,
    /// Facets round the back, and rows of them; how much it splits colors; unused.
    cut: vec4<f32>,
    /// The color of the light inside.
    heart: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> gems: array<Gem, 64>;

/// The stone being drawn: every stone shares one material, and its tag says which it is.
var<private> gem: Gem;

const TAU: f32 = 6.2831853;

/// A soft-edged window of light.
fn lamp(d: vec3<f32>, at: vec3<f32>, inner: f32, outer: f32) -> f32 {
    return smoothstep(outer, inner, dot(d, normalize(at)));
}

/// The light box: a few bright windows on dark, the same way round for every stone.
fn light_box(d: vec3<f32>) -> f32 {
    var l = 0.10 + 0.22 * smoothstep(-0.2, 1.0, d.y);
    l += 1.50 * lamp(d, vec3(-0.55, 0.75, 0.40), 0.93, 0.80);
    l += 0.75 * lamp(d, vec3(0.75, 0.45, 0.45), 0.92, 0.80);
    l += 0.80 * lamp(d, vec3(0.15, 0.55, -0.80), 0.90, 0.76);
    l += 0.45 * lamp(d, vec3(-0.80, 0.10, -0.45), 0.95, 0.84);
    l += 0.35 * lamp(d, vec3(0.20, -0.35, 0.90), 0.95, 0.80);
    return l;
}

fn chance(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.547);
}

/// Where a ray from inside leaves the stone (taken as a ball a little flatter than wide).
fn far_side(p: vec3<f32>, d: vec3<f32>) -> vec4<f32> {
    let b = dot(p, d);
    let t = max(-b + sqrt(max(b * b - dot(p, p) + 1.0, 0.0)), 0.02);
    return vec4(p + d * t, t);
}

/// The flat facet that covers point `q` of the far side.
fn back_facet(q: vec3<f32>) -> vec3<f32> {
    let row = floor(asin(clamp(normalize(q).y, -1.0, 1.0)) / (TAU / 4.0) * gem.cut.y);
    let turn = 0.5 * (row - 2.0 * floor(row / 2.0));
    let side = floor(atan2(q.z, q.x) / TAU * gem.cut.x + turn);
    let a = (side + 0.5 - turn) / gem.cut.x * TAU;
    let e = ((row + 0.5) / gem.cut.y + 0.10 * (chance(vec2(side, row)) - 0.5)) * TAU / 4.0;
    return vec3(cos(a) * cos(e), sin(e), sin(a) * cos(e));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    // How much of a gem this is: 0 rock, 0.5 frosted, 1 polished.
    let gemness = in.color.a;
    var out: FragmentOutput;
    if gemness < 0.25 {
        out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
        return out;
    }

    gem = gems[min(get_tag(in.instance_index), 63u)];
    let m = get_world_from_local(in.instance_index);
    let turn = mat3x3(m[0].xyz, m[1].xyz, m[2].xyz);
    let s2 = max(dot(turn[0], turn[0]), 1e-6);
    let s = sqrt(s2);
    let p = transpose(turn) * (in.world_position.xyz - m[3].xyz) / s2;
    let v = normalize(transpose(turn) * (view.world_position.xyz - in.world_position.xyz));
    // The facet's own flat direction, for the light inside; `soft` turns at the worn edges and
    // only catches glints. (Light bent by the thin edges breaks up into dots.)
    let soft = normalize(transpose(turn) * in.world_normal);
    var n = normalize(transpose(turn) * cross(dpdx(in.world_position.xyz), dpdy(in.world_position.xyz)));
    n = select(-n, n, dot(n, soft) > 0.0);

    // Into the stone, off two back facets, and out again.
    let d0 = refract(-v, n, 0.60);
    let q1 = far_side(p, d0);
    let f1 = back_facet(q1.xyz);
    let d1 = reflect(d0, f1);
    let q2 = far_side(q1.xyz, d1);
    let f2 = back_facet(q2.xyz);
    let d2 = reflect(d1, f2);
    let path = q1.w + 0.5 * q2.w;
    // Light that meets the back too squarely escapes: those facets go dark.
    let kept = 1.0 - 0.75 * smoothstep(0.80, 0.95, dot(d0, f1));
    var back = vec3(light_box(turn * d2 / s)) * kept;
    if gem.cut.z > 0.0 {
        // Colors part a little on the way, as in a diamond.
        let k = gem.cut.z;
        back = kept * vec3(light_box(normalize(turn * (d2 + f2 * k) / s)), back.x / kept, light_box(normalize(turn * (d2 - f2 * k) / s)));
    }

    let facing = clamp(dot(n, v), 0.0, 1.0);
    let body = gem.color.rgb;
    // Deeper where the light travelled further; the brightest facets run towards white.
    let deep = pow(body, vec3(0.55 + 0.75 * path));
    var col = deep * back * 2.0 + body * 0.17;
    let hot = smoothstep(1.25, 1.85, max(back.x, max(back.y, back.z)));
    col = mix(col, vec3(1.2) * mix(body, vec3(1.0), 0.55), hot * 0.45);

    // A light burning in the heart.
    if gem.color.a > 0.0 {
        let near = length(p - d0 * dot(p, d0));
        // It shows through the facets, so it breaks up where they do.
        let lit = gem.color.a * (0.55 + 0.75 * back.x);
        col += lit * (3.4 * exp(-near * near * 27.0) * gem.heart.rgb + 0.9 * exp(-near * near * 5.0) * body);
    }

    // What the surface itself mirrors.
    let mirror = light_box(normalize(turn * reflect(-v, soft) / s));
    let fresnel = 0.03 + 0.42 * pow(1.0 - facing, 4.0);
    col = col * (1.0 - fresnel) + mix(vec3(1.0), body, 0.35) * mirror * fresnel + vec3(0.60) * smoothstep(1.45, 1.78, mirror);

    // Frosted: the light scatters in the skin and no facet shows behind it.
    let day = clamp(0.5 + 0.5 * dot(in.world_normal, normalize(vec3(-0.45, 0.8, 0.35))), 0.0, 1.0);
    let frost = mix(body, vec3(0.75), 0.16) * (0.26 + 0.92 * day * day) + 0.10 * pow(1.0 - facing, 2.0);
    col = mix(frost, col, smoothstep(0.55, 0.95, gemness));

    out.color = main_pass_post_lighting_processing(pbr, vec4(col, 1.0));
    return out;
}

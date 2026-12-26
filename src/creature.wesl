// A creature's hide, and what is happening to it: frost from the top down, poison from the feet
// up, cracks in the armour round its middle, a flash when it is struck. Also the two ways to see
// through one (hidden and revealed) and the shield round it.
//
// A creature's vertex color is its place in the resting pose (see scripts/paint_creatures.py), so
// all of this stays on the body as it moves. Its mesh tag holds its state (`State::tag`).

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    mesh_view_bindings::{view, globals},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Hide {
    /// The light along its edge, and how strong it is.
    rim: vec4<f32>,
    /// The color of its glowing marks, and what to draw: 0 the creature, 1 its outline
    /// while it is hidden, 2 a hidden one that is revealed, 3 a shield.
    glow: vec4<f32>,
    /// How polished it is; 1 if it glows orange itself; 1 for an elite,
    /// whose own color shows through frost.
    coat: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> hide: Hide;

fn chance(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

/// Smooth noise, 0 to 1.
fn cloud(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(chance(i), chance(i + vec3(1.0, 0.0, 0.0)), u.x);
    let b = mix(chance(i + vec3(0.0, 1.0, 0.0)), chance(i + vec3(1.0, 1.0, 0.0)), u.x);
    let c = mix(chance(i + vec3(0.0, 0.0, 1.0)), chance(i + vec3(1.0, 0.0, 1.0)), u.x);
    let d = mix(chance(i + vec3(0.0, 1.0, 1.0)), chance(i + vec3(1.0, 1.0, 1.0)), u.x);
    return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

/// How far a spot is from the nearest crack between random plates (0 on it).
fn crack(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var near = 9.0;
    var next = 9.0;
    for (var k = 0; k < 27; k++) {
        let c = i + vec3(f32(k % 3), f32((k / 3) % 3), f32(k / 9)) - 1.0;
        let at = c + vec3(chance(c), chance(c + 17.0), chance(c + 41.0));
        let d = distance(p, at);
        if d < near {
            next = near;
            near = d;
        } else if d < next {
            next = d;
        }
    }
    return next - near;
}

/// `n` bits of the tag from bit `from`, as 0 to 1.
fn bits(tag: u32, start: u32, n: u32) -> f32 {
    return f32(extractBits(tag, start, n)) / f32((1u << n) - 1u);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var out: FragmentOutput;
    let tag = get_tag(in.instance_index);
    let v = normalize(view.world_position.xyz - in.world_position.xyz);
    var n = normalize(in.world_normal);
    n = select(-n, n, is_front);
    let edge = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    let place = in.color.xyz;
    let kind = i32(hide.glow.a + 0.5);
    let own = f32(extractBits(tag, 19u, 5u));

    // Its place in heights, and the same with an offset of its own.
    let at = vec3(place.x * 4.0 - 2.0, place.y, place.z * 4.0 - 2.0);
    let p = at + own * 3.7;

    if kind == 1 {
        // Hidden: only the outline shows, rippling like heat.
        let wave = 0.5 + 0.5 * sin(at.y * 16.0 - globals.time * 3.0 + 5.0 * cloud(p * 4.0 + globals.time * 0.6));
        let a = min((pow(edge, 1.7) * (0.35 + 0.50 * wave) + 0.04) * hide.rim.a, 0.9);
        out.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in, is_front), vec4(hide.rim.rgb * a, a * 0.85));
        return out;
    }

    if kind == 3 {
        // A shield: clear in the middle, bright at the edge, cracked as it weakens.
        let left = bits(tag, 0u, 5u);
        let q = place * 5.0 + own;
        let c = crack(q);
        let torn = (1.0 - left) * 1.15;
        let line = (1.0 - smoothstep(0.02, 0.07, c)) * smoothstep(1.0 - torn, 1.12 - torn, cloud(q * 0.9 + 3.0));
        let shine = smoothstep(0.80, 0.97, dot(n, normalize(vec3(-0.45, 0.75, 0.45))));
        let struck = bits(tag, 15u, 4u);
        let a = 0.05 + 0.75 * pow(edge, 2.6) + 0.30 * shine + 0.75 * line + 0.25 * struck;
        let col = mix(hide.rim.rgb, vec3(1.0), clamp(line + shine * 0.7, 0.0, 1.0));
        out.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in, is_front), vec4(col * a, a * 0.45));
        return out;
    }

    var body = in;
    body.color = vec4(1.0);
    var pbr = pbr_input_from_standard_material(body, is_front);
    let mark = pbr.material.base_color.a;
    let skin = smoothstep(0.55, 0.95, mark);
    let glows = max(1.0 - smoothstep(0.05, 0.45, mark), 1.0 - in.color.a);
    // Lighter on top, deeper at the foot.
    var col = pbr.material.base_color.rgb * mix(vec3(0.62, 0.60, 0.72), vec3(1.10), smoothstep(0.0, 0.75, at.y));
    var rough = mix(0.78, 0.30, hide.coat.x);
    var light = hide.glow.rgb * glows * (0.85 + 0.15 * sin(globals.time * 2.3 + own));

    let frost = bits(tag, 0u, 5u);
    let poison = bits(tag, 5u, 5u);
    let torn = bits(tag, 10u, 5u);
    let struck = bits(tag, 15u, 4u);
    if torn > 0.0 {
        // The middle third, thinning out above and below.
        let c = crack(p * 5.5);
        let band = smoothstep(0.26, 0.40, at.y) * (1.0 - smoothstep(0.60, 0.74, at.y)) * skin;
        let wide = 0.03 + 0.09 * torn;
        let line = (1.0 - smoothstep(wide * 0.4, wide, c)) * band;
        let heat = (1.0 - smoothstep(0.0, wide * 3.5, c)) * band;
        col = mix(col, vec3(0.10, 0.03, 0.02), clamp(heat * 0.9, 0.0, 1.0));
        light += mix(vec3(1.9, 0.52, 0.06), vec3(2.2, 1.9, 1.1), hide.coat.y) * line * (0.8 + 0.4 * torn) + vec3(0.42, 0.07, 0.0) * heat * 0.6;
    }
    if poison > 0.0 {
        let top = 0.05 + 0.33 * poison + 0.13 * (cloud(vec3(p.x, p.y * 0.35, p.z) * 9.0) - 0.5);
        let wet = (1.0 - smoothstep(top - 0.015, top + 0.015, at.y)) * mix(0.12, 1.0, skin);
        let lip = wet * smoothstep(top - 0.07, top - 0.01, at.y);
        let boil = smoothstep(0.60, 0.72, cloud(p * 11.0 - vec3(0.0, globals.time * 0.7, 0.0)));
        // On a green creature the wet part goes dark, or it wouldn't show.
        let green = clamp((col.g - max(col.r * 0.75, col.b * 1.4)) * 6.0, 0.0, 1.0);
        let deep = mix(vec3(0.06, 0.34, 0.03), vec3(0.01, 0.10, 0.05), green);
        col = mix(col, mix(deep, vec3(0.42, 0.86, 0.10), max(lip, boil * 0.7)), wet * 0.92);
        light += vec3(0.05, 0.20, 0.01) * wet * (1.0 - 0.9 * green) + vec3(0.12, 0.30, 0.02) * lip;
        rough = mix(rough, 0.18, wet);
    }
    if frost > 0.0 {
        let low = 1.0 - 0.27 * frost + 0.20 * (cloud(vec3(p.x, p.y * 0.4, p.z) * 8.0) - 0.5);
        let ice = smoothstep(low - 0.02, low + 0.03, at.y + 0.05 * n.y) * mix(0.08, 1.0, skin);
        let rime = smoothstep(0.35, 0.75, cloud(p * 22.0));
        // Thin in places: its own color shows through, or it would be all white from above.
        let thick = mix(0.12, mix(0.92, 0.55, hide.coat.z), smoothstep(0.42, 0.60, cloud(p * 7.0 + 9.0)));
        col = mix(col, mix(vec3(0.30, 0.62, 0.98), vec3(0.74, 0.92, 1.0), 0.25 + 0.75 * rime), ice * thick);
        light += vec3(0.02, 0.09, 0.22) * ice * thick;
        light += vec3(0.8, 0.95, 1.1) * ice * smoothstep(0.985, 1.0, chance(floor(p * 60.0)));
        rough = mix(rough, 0.35, ice);
    }
    pbr.material.base_color = vec4(col, 1.0);
    pbr.material.perceptual_roughness = rough;

    var lit = apply_pbr_lighting(pbr).rgb + light;
    // The edge catches the sky: more on top than below.
    // On snow it goes deep instead, since nothing gets brighter than the ground there.
    if hide.rim.a >= 0.0 {
        lit += hide.rim.rgb * hide.rim.a * pow(edge, 2.8) * (0.45 + 0.55 * smoothstep(-0.6, 0.8, n.y)) * mix(0.4, 1.0, skin);
    } else {
        lit = mix(lit, hide.rim.rgb * (0.4 + 0.6 * lit), -hide.rim.a * smoothstep(0.18, 0.72, edge));
    }
    // Struck: brighter for an instant, still its own color.
    lit = lit * (1.0 + 0.32 * struck) + vec3(0.07, 0.065, 0.06) * struck;
    var a = 1.0;
    if kind == 2 {
        a = clamp(0.62 + 0.38 * edge, 0.0, 1.0);
        lit = lit * a;
    }
    out.color = main_pass_post_lighting_processing(pbr, vec4(lit, a));
    return out;
}

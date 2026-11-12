struct Frame {
    view_proj: mat4x4<f32>,
};

struct Statics {
    tints: array<vec4<f32>, 16>,
    tiles: array<vec4<f32>, 1024>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> statics: Statics;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;
@group(0) @binding(4) var<storage, read> origins: array<vec4<f32>>;

struct Fog {
    color_end: vec4<f32>,
    eye_start: vec4<f32>,
};

@group(0) @binding(5) var<uniform> fog: Fog;

fn apply_fog(rgb: vec3<f32>, rel: vec3<f32>) -> vec3<f32> {
    let f = clamp(
        (length(rel) - fog.eye_start.w) / (fog.color_end.w - fog.eye_start.w),
        0.0,
        1.0,
    );
    return mix(rgb, fog.color_end.rgb, f);
}

struct VertexInput {
    @location(0) packed: vec2<u32>,
    @builtin(instance_index) section: u32,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv0: vec2<f32>,
    @location(1) uv1: vec2<f32>,
    @location(2) shade: f32,
    @location(3) @interpolate(flat) tint: vec3<f32>,
    @location(4) @interpolate(flat) overlay: f32,
    @location(5) rel: vec3<f32>,
};

fn corner_uv(face: u32, corner: u32) -> vec2<f32> {
    let hi = f32((corner >> 1u) & 1u);
    let lo = f32(((corner + 1u) >> 1u) & 1u);
    if face == 0u {
        return vec2<f32>(lo, 1.0 - hi);
    }
    if face == 1u {
        return vec2<f32>(lo, hi);
    }
    return vec2<f32>(hi, lo);
}

fn face_shade(face: u32) -> f32 {
    switch face {
        case 1u: {
            return 0.5;
        }
        case 2u, 3u: {
            return 0.8;
        }
        case 4u, 5u: {
            return 0.6;
        }
        default: {
            return 1.0;
        }
    }
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let w0 = in.packed.x;
    let w1 = in.packed.y;
    let local = vec3<f32>(
        f32(w0 & 0x1FFu),
        f32((w0 >> 9u) & 0x1FFu),
        f32((w0 >> 18u) & 0x1FFu),
    ) * (1.0 / 16.0);
    let corner = (w0 >> 27u) & 3u;
    let face = (w0 >> 29u) & 7u;
    let tile = w1 & 0xFFFu;
    let overlay_tile = (w1 >> 12u) & 0xFFFu;
    let tint_index = (w1 >> 24u) & 0xFu;

    let cuv = corner_uv(face, corner);
    let r0 = statics.tiles[tile];
    let r1 = statics.tiles[overlay_tile];

    var out: VertexOutput;
    let world = origins[in.section].xyz + local;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.rel = world - fog.eye_start.xyz;
    out.uv0 = mix(r0.xy, r0.zw, cuv);
    out.uv1 = mix(r1.xy, r1.zw, cuv);
    out.shade = face_shade(face);
    out.tint = statics.tints[tint_index].rgb;
    out.overlay = select(0.0, 1.0, overlay_tile != 0u);
    return out;
}

fn surface(uv0: vec2<f32>, uv1: vec2<f32>, tint: vec3<f32>, overlay: f32, shade: f32) -> vec4<f32> {
    let base = textureSampleLevel(atlas, atlas_sampler, uv0, 0.0);
    let over = textureSampleLevel(atlas, atlas_sampler, uv1, 0.0);
    let base_rgb = base.rgb * mix(tint, vec3<f32>(1.0), overlay);
    let rgb = mix(base_rgb, over.rgb * tint, over.a * overlay);
    return vec4<f32>(rgb * shade, base.a);
}

@fragment
fn fs_opaque(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = surface(in.uv0, in.uv1, in.tint, in.overlay, in.shade);
    return vec4<f32>(apply_fog(c.rgb, in.rel), 1.0);
}

@fragment
fn fs_cutout(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = surface(in.uv0, in.uv1, in.tint, in.overlay, in.shade);
    if c.a < 0.1 {
        discard;
    }
    return vec4<f32>(apply_fog(c.rgb, in.rel), 1.0);
}

@fragment
fn fs_translucent(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = surface(in.uv0, in.uv1, in.tint, in.overlay, in.shade);
    return vec4<f32>(apply_fog(c.rgb, in.rel), c.a);
}

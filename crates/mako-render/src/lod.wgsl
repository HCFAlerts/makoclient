struct Frame {
    view_proj: mat4x4<f32>,
    light: vec4<f32>,
    camera_block: vec4<i32>,
    camera_frac: vec4<f32>,
};

struct Fog {
    color_end: vec4<f32>,
    eye_start: vec4<f32>,
};

struct Tile {
    origin: vec2<i32>,
    cell: f32,
    skirt: f32,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> fog: Fog;
@group(0) @binding(2) var<storage, read> tiles: array<Tile>;

struct VertexInput {
    @location(0) grid: vec4<u32>,
    @location(1) color: vec4<f32>,
    @builtin(instance_index) tile: u32,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) rel: vec3<f32>,
};

fn level_brightness(level: f32) -> f32 {
    let b = clamp(level, 0.0, 15.0) / 15.0;
    let ambient = frame.light.z;
    return (b / (4.0 - 3.0 * b)) * (1.0 - ambient) + ambient;
}

fn sky_lightmap() -> vec3<f32> {
    let sun = frame.light.x;
    let s = level_brightness(15.0) * (sun * 0.95 + 0.05);
    let b = level_brightness(0.0) * (frame.light.w * 0.1 + 1.5);
    let s_rg = s * (sun * 0.65 + 0.35);
    let warm = vec3<f32>(b, b * ((b * 0.6 + 0.4) * 0.6 + 0.4), b * (b * b * 0.6 + 0.4));
    var c = clamp((vec3<f32>(s_rg, s_rg, s) + warm) * 0.96 + 0.03, vec3<f32>(0.0), vec3<f32>(1.0));
    let inv = vec3<f32>(1.0) - c;
    let boosted = vec3<f32>(1.0) - inv * inv * inv * inv;
    c = mix(c, boosted, frame.light.y);
    return clamp(c * 0.96 + 0.03, vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let tile = tiles[in.tile];
    var y = f32(in.grid.z | (in.grid.w << 8u)) * (1.0 / 16.0) - 64.0;
    if in.color.a > 0.5 {
        y -= tile.skirt;
    }
    let base = vec2<f32>(tile.origin - frame.camera_block.xz) - frame.camera_frac.xz;
    let rel = vec3<f32>(
        base.x + f32(in.grid.x) * tile.cell,
        y - frame.camera_frac.y,
        base.y + f32(in.grid.y) * tile.cell,
    );
    var out: VertexOutput;
    out.clip = frame.view_proj * vec4<f32>(rel, 1.0);
    out.color = in.color.rgb * sky_lightmap();
    out.rel = rel;
    return out;
}

fn fog_factor(distance: f32) -> f32 {
    if fog.eye_start.w < 0.0 {
        return 1.0 - exp(-fog.color_end.w * distance);
    }
    return clamp(
        (distance - fog.eye_start.w) / (fog.color_end.w - fog.eye_start.w),
        0.0,
        1.0,
    );
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var normal = normalize(cross(dpdx(in.rel), dpdy(in.rel)));
    if normal.y < 0.0 {
        normal = -normal;
    }
    let sun_dir = normalize(vec3<f32>(0.35, 0.85, 0.4));
    let slope = clamp(dot(normal, sun_dir) / 0.85, 0.0, 1.0);
    let shade = 0.6 + 0.4 * slope;
    let rgb = in.color * shade;
    let fogged = mix(rgb, fog.color_end.rgb, fog_factor(length(in.rel)));
    return vec4<f32>(fogged, 1.0);
}

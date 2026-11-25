struct Sky {
    view_proj: mat4x4<f32>,
    inverse_view_proj: mat4x4<f32>,
    celestial: mat4x4<f32>,
    sky: vec4<f32>,
    fog: vec4<f32>,
    void_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> sky: Sky;
@group(0) @binding(1) var body: texture_2d<f32>;
@group(0) @binding(2) var body_sampler: sampler;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

const SKY_DEPTH: f32 = 0.9999995;
const PLANE_HEIGHT: f32 = 16.0;

fn behind_everything(clip: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(clip.xy, clip.w * SKY_DEPTH, clip.w);
}

@vertex
fn vs_flat(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = behind_everything(sky.view_proj * vec4<f32>(v.pos, 1.0));
    out.pos = v.pos;
    out.uv = v.uv;
    out.color = v.color;
    return out;
}

@vertex
fn vs_plane(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = vec4<f32>(v.pos.xy, SKY_DEPTH, 1.0);
    out.pos = v.pos;
    out.uv = v.uv;
    out.color = v.color;
    return out;
}

fn unproject(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    let h = sky.inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
    return h.xyz / h.w;
}

@vertex
fn vs_celestial(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = behind_everything(sky.view_proj * (sky.celestial * vec4<f32>(v.pos, 1.0)));
    out.pos = v.pos;
    out.uv = v.uv;
    out.color = v.color;
    return out;
}

@fragment
fn fs_plane(v: VertexOut) -> @location(0) vec4<f32> {
    let origin = unproject(v.pos.xy, 0.0);
    let dir = unproject(v.pos.xy, 1.0) - origin;
    let up = dir.y > 0.0;
    let height = select(-PLANE_HEIGHT, PLANE_HEIGHT, up);
    let t = select(1.0e9, (height - origin.y) / dir.y, abs(dir.y) > 1.0e-9);
    let hit = origin + dir * t;
    let base = select(sky.void_color.rgb, sky.sky.rgb, up);
    let f = clamp(length(hit) / sky.params.y, 0.0, 1.0);
    return vec4<f32>(mix(base, sky.fog.rgb, f), 1.0);
}

@fragment
fn fs_color(v: VertexOut) -> @location(0) vec4<f32> {
    return v.color;
}

@fragment
fn fs_star(v: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(v.color.rgb, v.color.a * sky.params.x * sky.params.z);
}

@fragment
fn fs_body(v: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(body, body_sampler, v.uv);
    return vec4<f32>(texel.rgb, texel.a * sky.params.z);
}

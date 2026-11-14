struct Cloud {
    view_proj: mat4x4<f32>,
    tint: vec4<f32>,
    scroll: vec4<f32>,
    fog: vec4<f32>,
    eye: vec4<f32>,
};

@group(0) @binding(0) var<uniform> cloud: Cloud;
@group(0) @binding(1) var mask: texture_2d<f32>;
@group(0) @binding(2) var mask_sampler: sampler;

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

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    let world = v.pos + vec3<f32>(cloud.scroll.x, 0.0, 0.0);
    out.clip = cloud.view_proj * vec4<f32>(world, 1.0);
    out.pos = world;
    out.uv = v.uv;
    out.color = v.color;
    return out;
}

@fragment
fn fs_main(v: VertexOut) -> @location(0) vec4<f32> {
    let a = textureSample(mask, mask_sampler, v.uv).a;
    if (a < 0.5) {
        discard;
    }
    let f = clamp(
        (length(v.pos - cloud.eye.xyz) - cloud.fog.w) / (cloud.eye.w - cloud.fog.w),
        0.0,
        1.0,
    );
    let rgb = mix(v.color.rgb * cloud.tint.rgb, cloud.fog.rgb, f);
    return vec4<f32>(rgb, a * v.color.a);
}

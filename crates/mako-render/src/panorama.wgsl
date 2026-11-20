@group(0) @binding(0) var<uniform> panorama: Panorama;
@group(0) @binding(1) var face: texture_2d<f32>;
@group(0) @binding(2) var face_sampler: sampler;

struct Panorama {
    view_proj: mat4x4<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>) -> VertexOutput {
    return VertexOutput(panorama.view_proj * vec4<f32>(pos, 1.0), uv);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(face, face_sampler, input.uv);
}

@vertex
fn overlay_vs(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return VertexOutput(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment
fn overlay_fs(input: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, 0.35 * (1.0 - input.uv.y));
}

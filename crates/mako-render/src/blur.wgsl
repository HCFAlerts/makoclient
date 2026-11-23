@group(0) @binding(0) var background: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

struct Look {
    radius: f32,
    saturation: f32,
    brightness: f32,
    pad: f32,
}
@group(0) @binding(2) var<uniform> look: Look;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn fullscreen(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return VertexOutput(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}

fn blur(uv: vec2<f32>, direction: vec2<f32>) -> vec3<f32> {
    let near = direction * 1.384615;
    let far = direction * 3.230769;
    return textureSample(background, linear_sampler, uv).rgb * 0.227027
        + (textureSample(background, linear_sampler, uv + near).rgb
            + textureSample(background, linear_sampler, uv - near).rgb) * 0.316216
        + (textureSample(background, linear_sampler, uv + far).rgb
            + textureSample(background, linear_sampler, uv - far).rgb) * 0.070270;
}

@fragment
fn horizontal(input: VertexOutput) -> @location(0) vec4<f32> {
    let step = 2.4 * look.radius / f32(textureDimensions(background).x);
    return vec4<f32>(blur(input.uv, vec2<f32>(step, 0.0)), 1.0);
}

@fragment
fn vertical(input: VertexOutput) -> @location(0) vec4<f32> {
    let step = 1.2 * look.radius / f32(textureDimensions(background).y);
    let color = blur(input.uv, vec2<f32>(0.0, step));
    let gray = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let shaded = mix(vec3<f32>(gray), color, look.saturation) * look.brightness;
    return vec4<f32>(clamp(shaded, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

@fragment
fn vertical_plain(input: VertexOutput) -> @location(0) vec4<f32> {
    let step = 1.2 / f32(textureDimensions(background).y);
    return vec4<f32>(blur(input.uv, vec2<f32>(0.0, step)), 1.0);
}

@fragment
fn copy(input: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(background, linear_sampler, input.uv).rgb, 1.0);
}

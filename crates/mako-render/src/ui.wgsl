struct Screen {
    size: vec2<f32>,
    pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var glyphs: texture_2d<f32>;
@group(0) @binding(2) var glyph_sampler: sampler;
@group(0) @binding(3) var gui: texture_2d<f32>;
@group(0) @binding(4) var backdrop: texture_2d<f32>;
@group(0) @binding(5) var linear_sampler: sampler;
@group(0) @binding(6) var theme: texture_2d<f32>;
@group(0) @binding(7) var icons: texture_2d<f32>;

struct VertexIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) local: vec2<f32>,
    @location(4) half_size: vec2<f32>,
    @location(5) shape: vec2<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) local: vec2<f32>,
    @location(3) half_size: vec2<f32>,
    @location(4) shape: vec2<f32>,
};

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    let ndc = vec2<f32>(v.pos.x / screen.size.x * 2.0 - 1.0, 1.0 - v.pos.y / screen.size.y * 2.0);
    out.clip = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = v.uv;
    out.color = v.color;
    out.local = v.local;
    out.half_size = v.half_size;
    out.shape = v.shape;
    return out;
}

fn rounded_coverage(v: VertexOut) -> f32 {
    let radius = v.shape.x;
    let q = abs(v.local) - v.half_size + vec2<f32>(radius, radius);
    let d = length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - radius;
    return clamp(0.5 - d, 0.0, 1.0);
}

@fragment
fn fs_main(v: VertexOut) -> @location(0) vec4<f32> {
    if (v.shape.y > 4.5) {
        let texel = textureSample(icons, glyph_sampler, v.uv);
        return texel * v.color;
    }
    if (v.shape.y > 3.5) {
        let texel = textureSample(theme, linear_sampler, v.uv);
        return texel * v.color * vec4<f32>(1.0, 1.0, 1.0, rounded_coverage(v));
    }
    if (v.shape.y > 2.5) {
        let uv = v.clip.xy / screen.size;
        let texel = textureSample(backdrop, linear_sampler, uv).rgb;
        let rgb = mix(texel, v.color.rgb, v.color.a);
        return vec4<f32>(rgb, rounded_coverage(v));
    }
    if (v.shape.y > 1.5) {
        let texel = textureSample(gui, glyph_sampler, v.uv);
        return texel * v.color;
    }
    if (v.shape.y > 0.5) {
        let coverage = textureSample(glyphs, glyph_sampler, v.uv).r;
        return vec4<f32>(v.color.rgb, v.color.a * coverage);
    }
    let radius = v.shape.x;
    let q = abs(v.local) - v.half_size + vec2<f32>(radius, radius);
    let d = length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - radius;
    var coverage = clamp(0.5 - d, 0.0, 1.0);
    if (v.shape.y < 0.0) {
        coverage = coverage * clamp(0.5 + d - v.shape.y, 0.0, 1.0);
    }
    return vec4<f32>(v.color.rgb, v.color.a * coverage);
}

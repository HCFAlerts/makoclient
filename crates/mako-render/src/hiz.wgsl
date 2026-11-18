@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var finer: texture_2d<f32>;
@group(0) @binding(2) var coarser: texture_storage_2d<r32float, write>;

fn texel(at: vec2<i32>, top: vec2<i32>) -> vec2<i32> {
    return min(at, top);
}

@compute @workgroup_size(8, 8)
fn from_depth(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(coarser);
    if any(id.xy >= dims) {
        return;
    }
    let top = vec2<i32>(textureDimensions(depth)) - vec2<i32>(1);
    let base = vec2<i32>(id.xy) * 2;
    let d = max(
        max(textureLoad(depth, texel(base, top), 0), textureLoad(depth, texel(base + vec2<i32>(1, 0), top), 0)),
        max(textureLoad(depth, texel(base + vec2<i32>(0, 1), top), 0), textureLoad(depth, texel(base + vec2<i32>(1, 1), top), 0)),
    );
    textureStore(coarser, vec2<i32>(id.xy), vec4<f32>(d, 0.0, 0.0, 0.0));
}

@compute @workgroup_size(8, 8)
fn from_finer(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(coarser);
    if any(id.xy >= dims) {
        return;
    }
    let top = vec2<i32>(textureDimensions(finer)) - vec2<i32>(1);
    let base = vec2<i32>(id.xy) * 2;
    let d = max(
        max(textureLoad(finer, texel(base, top), 0).r, textureLoad(finer, texel(base + vec2<i32>(1, 0), top), 0).r),
        max(textureLoad(finer, texel(base + vec2<i32>(0, 1), top), 0).r, textureLoad(finer, texel(base + vec2<i32>(1, 1), top), 0).r),
    );
    textureStore(coarser, vec2<i32>(id.xy), vec4<f32>(d, 0.0, 0.0, 0.0));
}

struct Params {
    view_proj: mat4x4<f32>,
    planes: array<vec4<f32>, 6>,
    eye: vec4<f32>,
    eye_chunk: vec4<i32>,
    hiz: vec4<u32>,
    pages: vec4<u32>,
};

struct Record {
    min: vec3<f32>,
    page: u32,
    offset: u32,
    counts: array<u32, 3>,
    faces: array<u32, 21>,
    pad: array<u32, 3>,
};

override phase: u32 = 0u;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> records: array<Record>;
@group(0) @binding(2) var<storage, read_write> visible: array<u32>;
@group(0) @binding(3) var<storage, read> places: array<vec2<u32>>;
@group(0) @binding(4) var<storage, read_write> commands: array<u32>;
@group(0) @binding(5) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(6) var hiz: texture_2d<f32>;

const STAT_VISIBLE: u32 = 0u;
const STAT_OCCLUDED: u32 = 1u;
const STAT_DRAWS: u32 = 2u;
const STAT_QUADS: u32 = 3u;
const FIRST_COUNT: u32 = 4u;
const MARGIN: f32 = 1e-3;

fn in_distance(mn: vec3<f32>) -> bool {
    let reach = params.eye_chunk.z;
    if reach < 0 {
        return true;
    }
    let chunk = vec2<i32>(i32(floor(mn.x / 16.0)), i32(floor(mn.z / 16.0)));
    let d = abs(chunk - params.eye_chunk.xy);
    return max(d.x, d.y) <= reach;
}

fn in_frustum(mn: vec3<f32>, mx: vec3<f32>) -> bool {
    for (var i = 0u; i < 6u; i++) {
        let p = params.planes[i];
        let far = select(mn, mx, p.xyz >= vec3<f32>(0.0));
        if dot(p.xyz, far) + p.w < 0.0 {
            return false;
        }
    }
    return true;
}

fn hiz_depth(at: vec2<i32>, level: u32) -> f32 {
    let dims = vec2<i32>(textureDimensions(hiz, level));
    return textureLoad(hiz, min(at, dims - 1), i32(level)).r;
}

fn occluded(mn: vec3<f32>, mx: vec3<f32>) -> bool {
    var lo = vec2<f32>(1e30);
    var hi = vec2<f32>(-1e30);
    var nearest = 1.0;
    for (var i = 0u; i < 8u; i++) {
        let corner = vec3<f32>(
            select(mn.x, mx.x, (i & 1u) != 0u),
            select(mn.y, mx.y, (i & 2u) != 0u),
            select(mn.z, mx.z, (i & 4u) != 0u),
        );
        let clip = params.view_proj * vec4<f32>(corner, 1.0);
        if clip.w <= 1e-4 {
            return false;
        }
        let ndc = clip.xyz / clip.w;
        lo = min(lo, ndc.xy);
        hi = max(hi, ndc.xy);
        nearest = min(nearest, ndc.z);
    }
    if nearest <= 0.0 {
        return false;
    }
    let size = vec2<f32>(params.hiz.xy);
    let p0 = vec2<f32>(lo.x * 0.5 + 0.5, 0.5 - hi.y * 0.5) * size;
    let p1 = vec2<f32>(hi.x * 0.5 + 0.5, 0.5 - lo.y * 0.5) * size;
    let top = size - vec2<f32>(1.0);
    let a = vec2<i32>(clamp(floor(p0), vec2<f32>(0.0), top));
    let b = vec2<i32>(clamp(floor(p1), vec2<f32>(0.0), top));
    var level = 0u;
    loop {
        let shift = vec2<u32>(level + 1u);
        let ta = a >> shift;
        let tb = b >> shift;
        if all(tb - ta <= vec2<i32>(1)) {
            let depth = max(
                max(hiz_depth(ta, level), hiz_depth(vec2<i32>(tb.x, ta.y), level)),
                max(hiz_depth(vec2<i32>(ta.x, tb.y), level), hiz_depth(tb, level)),
            );
            return nearest > depth;
        }
        level += 1u;
        if level >= params.hiz.z {
            return false;
        }
    }
    return false;
}

fn facing(eye: vec3<f32>, mn: vec3<f32>, mx: vec3<f32>) -> u32 {
    var mask = 1u << 6u;
    if eye.y > mn.y - MARGIN {
        mask |= 1u;
    }
    if eye.y < mx.y + MARGIN {
        mask |= 2u;
    }
    if eye.z < mx.z + MARGIN {
        mask |= 4u;
    }
    if eye.z > mn.z - MARGIN {
        mask |= 8u;
    }
    if eye.x > mn.x - MARGIN {
        mask |= 16u;
    }
    if eye.x < mx.x + MARGIN {
        mask |= 32u;
    }
    return mask;
}

fn write_draw(slot: u32, record: Record, kind: u32, first: u32, len: u32) {
    let pages = params.pages.y;
    let place = places[kind * pages + record.page];
    let index = atomicAdd(&counts[FIRST_COUNT + (phase * 2u + kind) * pages + record.page], 1u);
    if index >= place.y {
        return;
    }
    let at = (phase * params.pages.z + place.x + index) * 5u;
    commands[at] = len / 4u * 6u;
    commands[at + 1u] = 1u;
    commands[at + 2u] = 0u;
    commands[at + 3u] = record.offset + first;
    commands[at + 4u] = slot;
    atomicAdd(&counts[STAT_DRAWS], 1u);
    atomicAdd(&counts[STAT_QUADS], len / 4u);
}

fn emit(slot: u32, record: Record, kind: u32, mask: u32) {
    if record.counts[kind] == 0u {
        return;
    }
    var pass_start = 0u;
    if kind == 1u {
        pass_start = record.counts[0];
    }
    var position = 0u;
    var start = 0u;
    var len = 0u;
    for (var face = 0u; face < 7u; face++) {
        let count = record.faces[kind * 7u + face];
        if count == 0u {
            continue;
        }
        if ((mask >> face) & 1u) != 0u {
            if len == 0u {
                start = position;
            }
            len += count;
        } else if len > 0u {
            write_draw(slot, record, kind, pass_start + start, len);
            len = 0u;
        }
        position += count;
    }
    if len > 0u {
        write_draw(slot, record, kind, pass_start + start, len);
    }
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let slot = id.x;
    if slot >= params.pages.w {
        return;
    }
    let record = records[slot];
    if record.counts[0] + record.counts[1] == 0u {
        if phase == 1u {
            visible[slot] = 0u;
        }
        return;
    }
    let mn = record.min;
    let mx = mn + vec3<f32>(16.0);
    let inside = in_distance(mn) && in_frustum(mn, mx);
    if phase == 0u {
        if !inside || visible[slot] == 0u {
            return;
        }
    } else {
        var seen = inside;
        if seen && (params.hiz.w & 1u) != 0u && occluded(mn - vec3<f32>(1.0), mx + vec3<f32>(1.0)) {
            seen = false;
            atomicAdd(&counts[STAT_OCCLUDED], 1u);
        }
        let before = visible[slot];
        visible[slot] = select(0u, 1u, seen);
        if !seen || before != 0u {
            return;
        }
    }
    atomicAdd(&counts[STAT_VISIBLE], 1u);
    let mask = facing(params.eye.xyz, mn, mx);
    emit(slot, record, 0u, mask);
    emit(slot, record, 1u, mask);
}

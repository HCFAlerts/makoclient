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
struct Page {
    list: vec2<u32>,
    pad: vec2<u32>,
    commands: vec4<u32>,
};

@group(0) @binding(3) var<storage, read> pages: array<Page>;
@group(0) @binding(4) var<storage, read_write> commands: array<u32>;
@group(0) @binding(5) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(6) var hiz: texture_2d<f32>;
@group(0) @binding(7) var<storage, read> order: array<u32>;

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

fn write_draw(at: u32, slot: u32, first: u32, len: u32) {
    let i = at * 5u;
    commands[i] = len / 4u * 6u;
    commands[i + 1u] = 1u;
    commands[i + 2u] = 0u;
    commands[i + 3u] = first;
    commands[i + 4u] = slot;
}

fn emit(slot: u32, record: Record, kind: u32, mask: u32, first: u32, room: u32, write: bool) -> u32 {
    if record.counts[kind] == 0u {
        return 0u;
    }
    var base = record.offset;
    if kind == 1u {
        base += record.counts[0];
    }
    var position = 0u;
    var start = 0u;
    var len = 0u;
    var runs = 0u;
    var quads = 0u;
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
            if write && first + runs < room {
                write_draw(first + runs, slot, base + start, len);
            }
            runs += 1u;
            quads += len / 4u;
            len = 0u;
        }
        position += count;
    }
    if len > 0u {
        if write && first + runs < room {
            write_draw(first + runs, slot, base + start, len);
        }
        runs += 1u;
        quads += len / 4u;
    }
    if write {
        atomicAdd(&counts[STAT_QUADS], quads);
    }
    return runs;
}


const GROUP: u32 = 256u;
const BATCH: u32 = 2048u;
const NONE: u32 = 0xFFFFFFFFu;

var<workgroup> sums: array<u32, 256>;
var<workgroup> batch: array<u32, 2048>;
var<workgroup> filled: u32;

fn scan(lane: u32, value: u32) -> vec2<u32> {
    sums[lane] = value;
    workgroupBarrier();
    for (var step = 1u; step < GROUP; step <<= 1u) {
        var add = 0u;
        if lane >= step {
            add = sums[lane - step];
        }
        workgroupBarrier();
        sums[lane] += add;
        workgroupBarrier();
    }
    let result = vec2<u32>(sums[lane] - value, sums[GROUP - 1u]);
    workgroupBarrier();
    return result;
}

fn distance_key(slot: u32) -> f32 {
    let d = records[slot].min + vec3<f32>(8.0) - params.eye.xyz;
    return d.x * d.x + d.y * d.y + d.z * d.z;
}

fn sooner(a: u32, b: u32) -> bool {
    if a == NONE {
        return false;
    }
    if b == NONE {
        return true;
    }
    let ka = distance_key(a);
    let kb = distance_key(b);
    if ka != kb {
        return ka < kb;
    }
    return a < b;
}

fn flush(lane: u32, page: u32, done: ptr<function, vec2<u32>>) {
    let n = workgroupUniformLoad(&filled);
    if n == 0u {
        return;
    }
    var size = 2u;
    while size < n {
        size <<= 1u;
    }
    for (var base = 0u; base < size; base += GROUP) {
        let i = base + lane;
        if i >= n && i < size {
            batch[i] = NONE;
        }
    }
    workgroupBarrier();
    for (var k = 2u; k <= size; k <<= 1u) {
        for (var j = k >> 1u; j > 0u; j >>= 1u) {
            for (var base = 0u; base < size; base += GROUP) {
                let i = base + lane;
                let partner = i ^ j;
                if i < size && partner > i {
                    let a = batch[i];
                    let b = batch[partner];
                    let up = (i & k) == 0u;
                    if (up && sooner(b, a)) || (!up && sooner(a, b)) {
                        batch[i] = b;
                        batch[partner] = a;
                    }
                }
            }
            workgroupBarrier();
        }
    }
    let info = pages[page];
    let command_base = phase * params.pages.z;
    for (var chunk = 0u; chunk < n; chunk += GROUP) {
        let e = chunk + lane;
        var slot = 0u;
        var record: Record;
        var mask = 0u;
        var want = 0u;
        if e < n {
            slot = batch[e];
            record = records[slot];
            mask = facing(params.eye.xyz, record.min, record.min + vec3<f32>(16.0));
            want = emit(slot, record, 0u, mask, 0u, 0u, false)
                | (emit(slot, record, 1u, mask, 0u, 0u, false) << 16u);
        }
        let s = scan(lane, want);
        if e < n {
            atomicAdd(&counts[STAT_VISIBLE], 1u);
            atomicAdd(&counts[STAT_DRAWS], (want & 0xFFFFu) + (want >> 16u));
            emit(slot, record, 0u, mask, command_base + info.commands.x + (*done).x + (s.x & 0xFFFFu), command_base + info.commands.x + info.commands.y, true);
            emit(slot, record, 1u, mask, command_base + info.commands.z + (*done).y + (s.x >> 16u), command_base + info.commands.z + info.commands.w, true);
        }
        *done += vec2<u32>(s.y & 0xFFFFu, s.y >> 16u);
    }
    workgroupBarrier();
    if lane == 0u {
        filled = 0u;
    }
    workgroupBarrier();
}

@compute @workgroup_size(256)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let page = group.x;
    let info = pages[page];
    let total = info.list.y;
    var done = vec2<u32>(0u);
    if lane == 0u {
        filled = 0u;
    }
    workgroupBarrier();
    for (var chunk = 0u; chunk < total; chunk += GROUP) {
        if workgroupUniformLoad(&filled) > BATCH - GROUP {
            flush(lane, page, &done);
        }
        let i = chunk + lane;
        var draw = false;
        var slot = 0u;
        if i < total {
            slot = order[info.list.x + i];
            let record = records[slot];
            if record.counts[0] + record.counts[1] != 0u {
                let mn = record.min;
                let mx = mn + vec3<f32>(16.0);
                let inside = in_distance(mn) && in_frustum(mn, mx);
                if phase == 0u {
                    draw = inside && visible[slot] != 0u;
                } else {
                    var seen = inside;
                    if seen && (params.hiz.w & 1u) != 0u
                        && occluded(mn - vec3<f32>(1.0), mx + vec3<f32>(1.0)) {
                        seen = false;
                        atomicAdd(&counts[STAT_OCCLUDED], 1u);
                    }
                    draw = seen && visible[slot] == 0u;
                    visible[slot] = select(0u, 1u, seen);
                }
            }
        }
        let s = scan(lane, select(0u, 1u, draw));
        let at = workgroupUniformLoad(&filled);
        if draw {
            batch[at + s.x] = slot;
        }
        workgroupBarrier();
        if lane == 0u {
            filled = at + s.y;
        }
        workgroupBarrier();
    }
    flush(lane, page, &done);
    if lane == 0u {
        let pages_cap = params.pages.y;
        atomicStore(&counts[FIRST_COUNT + (phase * 2u) * pages_cap + page], min(done.x, info.commands.y));
        atomicStore(&counts[FIRST_COUNT + (phase * 2u + 1u) * pages_cap + page], min(done.y, info.commands.w));
    }
}
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Sky,
    FarTerrain,
    TerrainOpaque,
    TerrainCutout,
    Entities,
    BlockEntities,
    Translucent,
    Weather,
    Clouds,
    Particles,
    Hand,
    Hud,
    Post,
    World,
}

pub const SECTIONS: [Section; 14] = [
    Section::Sky,
    Section::FarTerrain,
    Section::TerrainOpaque,
    Section::TerrainCutout,
    Section::Entities,
    Section::BlockEntities,
    Section::Translucent,
    Section::Weather,
    Section::Clouds,
    Section::Particles,
    Section::Hand,
    Section::Hud,
    Section::Post,
    Section::World,
];

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sky => "sky",
            Self::FarTerrain => "far terrain",
            Self::TerrainOpaque => "terrain opaque",
            Self::TerrainCutout => "terrain cutout",
            Self::Entities => "entities",
            Self::BlockEntities => "block entities",
            Self::Translucent => "translucent",
            Self::Weather => "weather",
            Self::Clouds => "clouds",
            Self::Particles => "particles",
            Self::Hand => "hand",
            Self::Hud => "hud and text",
            Self::Post => "post and blur",
            Self::World => "world pass",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimingMode {
    #[default]
    Unsupported,
    Passes,
    Sections,
}

impl TimingMode {
    pub fn from_features(features: wgpu::Features) -> Self {
        let inside = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES;
        if features.contains(inside) {
            Self::Sections
        } else if features.contains(wgpu::Features::TIMESTAMP_QUERY) {
            Self::Passes
        } else {
            Self::Unsupported
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::Passes => "per pass",
            Self::Sections => "per section",
        }
    }

    pub fn features() -> wgpu::Features {
        wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES
    }
}

const MAX_MARKS: usize = 32;
const SAMPLE_EVERY: u64 = 8;
const SLOTS: usize = 8;
const SLOT_BYTES: u64 = MAX_MARKS as u64 * 8;
const FREE: u8 = 0;
const IN_FLIGHT: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

struct Slot {
    readback: wgpu::Buffer,
    state: Arc<AtomicU8>,
    labels: [Option<Section>; MAX_MARKS],
    marks: usize,
}

pub struct Readback {
    parts: [Option<(wgpu::Buffer, Arc<AtomicU8>)>; 2],
}

impl Readback {
    pub(crate) fn new(buffer: wgpu::Buffer, state: Arc<AtomicU8>) -> Self {
        Self {
            parts: [Some((buffer, state)), None],
        }
    }

    pub(crate) fn join(first: Option<Self>, second: Option<Self>) -> Option<Self> {
        match (first, second) {
            (Some(mut first), Some(second)) => {
                first.parts[1] = second.parts.into_iter().flatten().next();
                Some(first)
            }
            (first, second) => first.or(second),
        }
    }

    pub fn map(self) {
        for (buffer, state) in self.parts.into_iter().flatten() {
            buffer.map_async(wgpu::MapMode::Read, .., move |result| {
                let next = if result.is_ok() { READY } else { FAILED };
                state.store(next, Ordering::Release);
            });
        }
    }
}

struct Queries {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    slots: Vec<Slot>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SectionTiming {
    pub name: &'static str,
    pub avg_ms: f64,
    pub max_ms: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpuTimings {
    pub mode: TimingMode,
    pub frames: u64,
    pub skipped_frames: u64,
    pub avg_frame_ms: f64,
    pub max_frame_ms: f64,
    pub sections: Vec<SectionTiming>,
}

#[derive(Default)]
struct Totals {
    sum_ns: [f64; SECTIONS.len()],
    max_ns: [f64; SECTIONS.len()],
    frame_sum_ns: f64,
    frame_max_ns: f64,
    frames: u64,
    skipped: u64,
}

pub struct GpuTimer {
    mode: TimingMode,
    period_ns: f64,
    queries: Option<Queries>,
    current: Option<usize>,
    next: Cell<usize>,
    labels: [Cell<Option<Section>>; MAX_MARKS],
    totals: Totals,
    frame: u64,
}

fn sampled(frame: u64) -> bool {
    frame.is_multiple_of(SAMPLE_EVERY)
}

impl GpuTimer {
    pub fn new(device: &wgpu::Device, period_ns: f32) -> Self {
        Self {
            mode: TimingMode::from_features(device.features()),
            period_ns: f64::from(period_ns),
            queries: None,
            current: None,
            next: Cell::new(0),
            labels: std::array::from_fn(|_| Cell::new(None)),
            totals: Totals::default(),
            frame: 0,
        }
    }

    pub fn mode(&self) -> TimingMode {
        self.mode
    }

    pub fn enabled(&self) -> bool {
        self.queries.is_some()
    }

    pub fn set_enabled(&mut self, device: &wgpu::Device, enabled: bool) {
        if !enabled || self.mode == TimingMode::Unsupported {
            self.queries = None;
            self.current = None;
            return;
        }
        if self.queries.is_some() {
            return;
        }
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("gpu timing"),
            ty: wgpu::QueryType::Timestamp,
            count: (MAX_MARKS * SLOTS) as u32,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu timing resolve"),
            size: SLOT_BYTES * SLOTS as u64,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let slots = (0..SLOTS)
            .map(|_| Slot {
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu timing readback"),
                    size: SLOT_BYTES,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
                labels: [None; MAX_MARKS],
                marks: 0,
            })
            .collect();
        self.queries = Some(Queries {
            set,
            resolve,
            slots,
        });
    }

    pub fn begin_frame(&mut self) {
        self.current = None;
        self.next.set(0);
        if self.queries.is_none() {
            return;
        }
        self.collect();
        self.frame = self.frame.wrapping_add(1);
        if !sampled(self.frame) {
            return;
        }
        let Some(queries) = &self.queries else {
            return;
        };
        self.current = queries
            .slots
            .iter()
            .position(|slot| slot.state.load(Ordering::Acquire) == FREE);
        if self.current.is_none() {
            self.totals.skipped += 1;
        }
    }

    fn query(&self, label: Option<Section>) -> Option<(&wgpu::QuerySet, u32)> {
        let slot = self.current?;
        let queries = self.queries.as_ref()?;
        let mark = self.next.get();
        if mark >= MAX_MARKS {
            return None;
        }
        self.next.set(mark + 1);
        self.labels[mark].set(label);
        Some((&queries.set, (slot * MAX_MARKS + mark) as u32))
    }

    pub fn start(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.mode != TimingMode::Sections {
            return;
        }
        if let Some((set, index)) = self.query(None) {
            encoder.write_timestamp(set, index);
        }
    }

    pub fn mark(&self, pass: &mut wgpu::RenderPass<'_>, section: Section) {
        if self.mode != TimingMode::Sections {
            return;
        }
        if let Some((set, index)) = self.query(Some(section)) {
            pass.write_timestamp(set, index);
        }
    }

    pub fn mark_encoder(&self, encoder: &mut wgpu::CommandEncoder, section: Section) {
        if self.mode != TimingMode::Sections {
            return;
        }
        if let Some((set, index)) = self.query(Some(section)) {
            encoder.write_timestamp(set, index);
        }
    }

    pub fn pass_writes(&self, section: Section) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        if self.mode != TimingMode::Passes || self.next.get() + 2 > MAX_MARKS {
            return None;
        }
        let (set, begin) = self.query(None)?;
        let (_, end) = self.query(Some(section))?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: set,
            beginning_of_pass_write_index: Some(begin),
            end_of_pass_write_index: Some(end),
        })
    }

    pub fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) -> Option<Readback> {
        let index = self.current.take()?;
        let marks = self.next.replace(0);
        let queries = self.queries.as_mut()?;
        if marks < 2 {
            return None;
        }
        let first = (index * MAX_MARKS) as u32;
        let offset = SLOT_BYTES * index as u64;
        encoder.resolve_query_set(
            &queries.set,
            first..first + marks as u32,
            &queries.resolve,
            offset,
        );
        let slot = &mut queries.slots[index];
        encoder.copy_buffer_to_buffer(
            &queries.resolve,
            offset,
            &slot.readback,
            0,
            marks as u64 * 8,
        );
        for (label, cell) in slot.labels.iter_mut().zip(&self.labels) {
            *label = cell.get();
        }
        slot.marks = marks;
        slot.state.store(IN_FLIGHT, Ordering::Release);
        Some(Readback::new(slot.readback.clone(), slot.state.clone()))
    }

    fn collect(&mut self) {
        let Some(queries) = &self.queries else {
            return;
        };
        let mut ticks = [0u64; MAX_MARKS];
        for slot in &queries.slots {
            match slot.state.load(Ordering::Acquire) {
                READY => {}
                FAILED => {
                    slot.state.store(FREE, Ordering::Release);
                    continue;
                }
                _ => continue,
            }
            let marks = slot.marks.min(MAX_MARKS);
            let read = match slot.readback.get_mapped_range(..marks as u64 * 8) {
                Ok(view) => {
                    for (tick, bytes) in ticks.iter_mut().zip(view.as_chunks::<8>().0) {
                        *tick = u64::from_le_bytes(*bytes);
                    }
                    true
                }
                Err(_) => false,
            };
            slot.readback.unmap();
            slot.state.store(FREE, Ordering::Release);
            if read {
                self.totals
                    .add(&ticks[..marks], &slot.labels[..marks], self.period_ns);
            }
        }
    }

    pub fn reset(&mut self) {
        self.totals = Totals::default();
    }

    pub fn timings(&self) -> GpuTimings {
        let totals = &self.totals;
        let frames = totals.frames.max(1) as f64;
        let ms = |ns: f64| ns / 1e6;
        GpuTimings {
            mode: self.mode,
            frames: totals.frames,
            skipped_frames: totals.skipped,
            avg_frame_ms: ms(totals.frame_sum_ns / frames),
            max_frame_ms: ms(totals.frame_max_ns),
            sections: SECTIONS
                .iter()
                .filter(|section| totals.sum_ns[section.index()] > 0.0)
                .map(|section| SectionTiming {
                    name: section.name(),
                    avg_ms: ms(totals.sum_ns[section.index()] / frames),
                    max_ms: ms(totals.max_ns[section.index()]),
                })
                .collect(),
        }
    }
}

impl Totals {
    fn add(&mut self, ticks: &[u64], labels: &[Option<Section>], period_ns: f64) {
        let (Some(&first), Some(&last)) = (ticks.first(), ticks.last()) else {
            return;
        };
        if last <= first {
            return;
        }
        let mut frame = [0.0f64; SECTIONS.len()];
        for (pair, label) in ticks.windows(2).zip(&labels[1..]) {
            if let (Some(section), [begin, end]) = (label, pair)
                && end >= begin
            {
                frame[section.index()] += (end - begin) as f64 * period_ns;
            }
        }
        for (i, ns) in frame.into_iter().enumerate() {
            self.sum_ns[i] += ns;
            self.max_ns[i] = self.max_ns[i].max(ns);
        }
        let total = (last - first) as f64 * period_ns;
        self.frame_sum_ns += total;
        self.frame_max_ns = self.frame_max_ns.max(total);
        self.frames += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_frame_in_every_eight_is_timed() {
        let timed = (1..=64).filter(|&frame| sampled(frame)).count();
        assert_eq!(timed, 8);
        assert!(sampled(SAMPLE_EVERY));
        assert!(!sampled(SAMPLE_EVERY + 1));
    }

    #[test]
    fn sections_are_listed_in_order() {
        for (i, section) in SECTIONS.iter().enumerate() {
            assert_eq!(section.index(), i);
        }
    }

    #[test]
    fn each_mark_ends_the_section_it_names() {
        let mut totals = Totals::default();
        totals.add(
            &[100, 150, 400, 400, 1000],
            &[
                None,
                Some(Section::Sky),
                Some(Section::TerrainOpaque),
                None,
                Some(Section::Hud),
            ],
            2.0,
        );
        assert_eq!(totals.frames, 1);
        assert_eq!(totals.frame_sum_ns, 1800.0);
        assert_eq!(totals.sum_ns[Section::Sky.index()], 100.0);
        assert_eq!(totals.sum_ns[Section::TerrainOpaque.index()], 500.0);
        assert_eq!(totals.sum_ns[Section::Hud.index()], 1200.0);
    }

    #[test]
    fn a_section_marked_twice_adds_up_and_broken_frames_are_skipped() {
        let mut totals = Totals::default();
        totals.add(
            &[0, 10, 30, 70],
            &[None, Some(Section::Hud), None, Some(Section::Hud)],
            1.0,
        );
        assert_eq!(totals.sum_ns[Section::Hud.index()], 50.0);
        totals.add(&[50, 10], &[None, Some(Section::Sky)], 1.0);
        totals.add(&[], &[], 1.0);
        assert_eq!(totals.frames, 1);
        assert_eq!(totals.sum_ns[Section::Sky.index()], 0.0);
    }

    #[test]
    fn the_mode_follows_the_device_features() {
        assert_eq!(
            TimingMode::from_features(wgpu::Features::empty()),
            TimingMode::Unsupported
        );
        assert_eq!(
            TimingMode::from_features(wgpu::Features::TIMESTAMP_QUERY),
            TimingMode::Passes
        );
        assert_eq!(
            TimingMode::from_features(TimingMode::features()),
            TimingMode::Sections
        );
    }
}

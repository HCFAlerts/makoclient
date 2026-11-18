use crate::queue_gate::GatedQueue;
use std::num::NonZeroU64;

const SLOT_SIZE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    World,
    Sky,
    Boxes,
    Entities,
    Gui,
    Hand,
    Cracks,
    Outline,
    Screen,
    Clouds,
    Tiles,
    Shadows,
    Particles,
    Cull,
}

const SLOTS: usize = 14;

pub struct FrameUniforms {
    buffer: wgpu::Buffer,
    bytes: Vec<u8>,
}

impl FrameUniforms {
    pub fn new(device: &wgpu::Device) -> Self {
        let size = SLOT_SIZE * SLOTS;
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame uniforms"),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            bytes: vec![0; size],
        }
    }

    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    pub fn binding(&self, slot: Slot, size: u64) -> wgpu::BindingResource<'_> {
        slot_binding(&self.buffer, slot, size)
    }

    pub fn set(&mut self, slot: Slot, data: &[u8]) {
        debug_assert!(data.len() <= SLOT_SIZE);
        let start = slot as usize * SLOT_SIZE;
        self.bytes[start..start + data.len()].copy_from_slice(data);
    }

    pub fn flush(&self, queue: &GatedQueue) {
        queue.write_buffer(&self.buffer, 0, &self.bytes);
    }
}

pub fn slot_binding(buffer: &wgpu::Buffer, slot: Slot, size: u64) -> wgpu::BindingResource<'_> {
    debug_assert!(size as usize <= SLOT_SIZE);
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: (slot as usize * SLOT_SIZE) as u64,
        size: NonZeroU64::new(size),
    })
}

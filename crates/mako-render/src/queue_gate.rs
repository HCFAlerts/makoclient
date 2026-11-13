use std::ops::Deref;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const SPIN: Duration = Duration::from_micros(300);

#[derive(Default)]
pub struct Gate {
    pending: AtomicU32,
    lock: Mutex<()>,
    idle: Condvar,
    blocked_ns: AtomicU64,
}

impl Gate {
    pub fn begin(&self) {
        self.pending.fetch_add(1, Ordering::AcqRel);
    }

    pub fn finish(&self) {
        if self.pending.fetch_sub(1, Ordering::AcqRel) == 1 {
            let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
            self.idle.notify_all();
        }
    }

    pub fn wait_idle(&self) {
        if self.pending.load(Ordering::Acquire) == 0 {
            return;
        }
        let start = Instant::now();
        while start.elapsed() < SPIN {
            if self.pending.load(Ordering::Acquire) == 0 {
                self.blocked_ns
                    .fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
                return;
            }
            std::hint::spin_loop();
        }
        let mut guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        while self.pending.load(Ordering::Acquire) != 0 {
            guard = self
                .idle
                .wait(guard)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(guard);
        self.blocked_ns
            .fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }

    pub fn take_blocked(&self) -> Duration {
        Duration::from_nanos(self.blocked_ns.swap(0, Ordering::Relaxed))
    }
}

#[derive(Clone)]
pub struct GatedQueue {
    queue: wgpu::Queue,
    gate: Arc<Gate>,
}

impl GatedQueue {
    pub fn new(queue: wgpu::Queue, gate: Arc<Gate>) -> Self {
        Self { queue, gate }
    }

    pub fn gate(&self) -> &Arc<Gate> {
        &self.gate
    }

    pub fn raw(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn write_buffer(&self, buffer: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]) {
        self.gate.wait_idle();
        self.queue.write_buffer(buffer, offset, data);
    }

    pub fn write_texture(
        &self,
        texture: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    ) {
        self.gate.wait_idle();
        self.queue.write_texture(texture, data, layout, size);
    }
}

impl Deref for GatedQueue {
    type Target = wgpu::Queue;

    fn deref(&self) -> &wgpu::Queue {
        &self.queue
    }
}

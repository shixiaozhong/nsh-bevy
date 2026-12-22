//! Per-canvas measurements. No waiting for GPU results on the UI thread.
use crate::graph::Graph;
use bevy::{gltf::Gltf, prelude::*};
use nsh_gpu::{GpuFrame, wgpu};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

struct Timer {
    timestamps: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    staging: wgpu::Buffer,
    // Zero means there is one read in flight. One means no sample.
    nanos: Arc<AtomicU64>,
    recording: bool,
}

impl Timer {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("nsh-bevy timing"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as U;
        Self {
            timestamps: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Bevy update"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer(256, U::QUERY_RESOLVE | U::COPY_SRC),
            staging: buffer(16, U::MAP_READ | U::COPY_DST),
            nanos: Arc::new(AtomicU64::new(1)),
            recording: false,
        }
    }

    fn begin(&mut self, frame: &GpuFrame) -> Option<f64> {
        let last = self.nanos.swap(0, Ordering::AcqRel);
        if last == 0 {
            return None;
        }
        let mut encoder = frame.device().create_command_encoder(&default());
        encoder.write_timestamp(&self.timestamps, 0);
        frame.queue().submit([encoder.finish()]);
        self.recording = true;
        (last > 1).then_some(last as f64 / 1e6)
    }

    fn end(&mut self, frame: &GpuFrame) {
        if !self.recording {
            return;
        }
        self.recording = false;
        let mut encoder = frame.device().create_command_encoder(&default());
        encoder.write_timestamp(&self.timestamps, 1);
        encoder.resolve_query_set(&self.timestamps, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.staging, 0, 16);
        let period = frame.queue().get_timestamp_period() as f64;
        frame.queue().submit([encoder.finish()]);
        let buffer = self.staging.clone();
        let nanos = self.nanos.clone();
        self.staging
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let mut elapsed = 1;
                if result.is_ok() {
                    if let Ok(view) = buffer.slice(..).get_mapped_range() {
                        let start = u64::from_le_bytes(view[0..8].try_into().unwrap());
                        let end = u64::from_le_bytes(view[8..16].try_into().unwrap());
                        elapsed = (end.saturating_sub(start) as f64 * period) as u64;
                    }
                    buffer.unmap();
                }
                nanos.store(elapsed.max(1), Ordering::Release);
            });
    }
}

#[derive(Default)]
pub struct Monitor {
    live: bool,
    always: bool,
    run: u64,
    remaining: usize,
    warmup: u64,
    started: Option<Instant>,
    samples: Vec<f64>,
    timer: Option<Timer>,
    gpu_ms: Option<f64>,
    pub pick_us: Option<f64>,
    pub decode_ms: f64,
    sync_ms: f64,
    changed: usize,
    positions: usize,
    full: bool,
}

impl Monitor {
    pub fn configure(&mut self, value: Option<&Value>) {
        let p = value.unwrap_or(&Value::Null);
        self.live = p["live"] == true;
        self.always = p["always"] == true;
        let run = p["run"].as_u64().unwrap_or_default();
        if run != self.run {
            self.run = run;
            self.stop();
            if run > 0 {
                self.remaining = p["frames"].as_u64().unwrap_or(30).clamp(1, 3600) as usize;
                self.warmup = p["warmup"].as_u64().unwrap_or(5).min(600);
            }
        }
        if !self.live && self.remaining == 0 {
            self.stop();
        }
    }
    pub fn reset_device(&mut self) {
        self.stop();
        self.pick_us = None;
        self.decode_ms = 0.;
    }
    pub fn stop(&mut self) {
        self.remaining = 0;
        self.samples.clear();
        self.started = None;
        self.timer = None;
        self.gpu_ms = None;
    }
    pub fn active(&self) -> bool {
        self.always || self.remaining > 0
    }
    pub fn synced(&mut self, start: Instant, changed: usize, positions: usize, full: bool) {
        self.sync_ms = self.decode_ms + start.elapsed().as_secs_f64() * 1e3;
        self.changed = changed;
        self.positions = positions;
        self.full = full;
    }
    pub fn begin_gpu(&mut self, frame: &GpuFrame) {
        if (!self.live && self.remaining == 0)
            || !frame.device().features().contains(
                wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
            )
        {
            return;
        }
        if let Some(ms) = self
            .timer
            .get_or_insert_with(|| Timer::new(frame.device()))
            .begin(frame)
        {
            self.gpu_ms = Some(ms);
        }
    }
    pub fn end_gpu(&mut self, frame: &GpuFrame) {
        if let Some(t) = &mut self.timer {
            t.end(frame);
        }
    }

    pub fn finish(
        &mut self,
        frame: &mut GpuFrame,
        world: &World,
        graph: &Graph,
        started: Instant,
        busy: bool,
        idle: bool,
    ) {
        let bench = self.remaining != 0;
        if !bench && !self.live {
            return;
        }
        if bench {
            if busy {
                return;
            }
            if self.warmup > 0 {
                self.warmup -= 1;
                return;
            }
            self.remaining -= 1;
        }
        let now = Instant::now();
        let first = *self.started.get_or_insert(started);
        let elapsed = started.duration_since(first).as_secs_f64();
        self.samples
            .push(now.duration_since(started).as_secs_f64() * 1e3);
        let idle = idle && !self.always && !bench;
        if self.remaining > 0 || (!bench && !idle && elapsed < 0.5) {
            return;
        }
        let n = self.samples.len();
        let recent = self.samples[n.saturating_sub(30)..].to_vec();
        self.samples.sort_unstable_by(f64::total_cmp);
        let fps = if n < 2 || idle {
            0.
        } else {
            (n - 1) as f64 / elapsed.max(1e-9)
        };
        frame.emit("stats",json!({
            "run":if bench {self.run}else{0}, "frames":n, "fps":fps,"idle":idle,
            "cpuSamplesMs":recent, "cpuMs":self.samples.iter().sum::<f64>()/n as f64,
            "p95Ms":self.samples[(n*95).div_ceil(100)-1],"gpuSpanMs":self.gpu_ms,
            "pickUs":self.pick_us,"syncMs":self.sync_ms,"changedNodes":self.changed,
            "positionsSent":self.positions,"full":self.full,
            "width":frame.width(),"height":frame.height(),"adapter":frame.device().adapter_info().name,
            "entities":world.entities().count_spawned(),
            "instances":graph.instance_count(),"batches":graph.batch_count(),
            "meshes":world.resource::<Assets<Mesh>>().len(),
            "materials":world.resource::<Assets<StandardMaterial>>().len(),
            "images":world.resource::<Assets<Image>>().len(),
            "models":world.resource::<Assets<Gltf>>().len(),
            "clips":world.resource::<Assets<AnimationClip>>().len()
        }));
        self.started = None;
        self.samples.clear();
        if !self.live {
            self.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn benchmark_is_bounded_and_only_restarts_on_a_new_id() {
        let mut m = Monitor::default();
        let config = json!({"run":1,"warmup":999,"frames":99999});
        m.configure(Some(&config));
        assert_eq!((m.remaining, m.warmup), (3600, 600));
        m.stop();
        m.configure(Some(&config));
        assert!(!m.active());
        m.configure(Some(&json!({"run":2})));
        assert_eq!(m.remaining, 30);
        m.configure(None);
        assert!(!m.active());
    }
}

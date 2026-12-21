use crate::stats::Monitor;
use std::time::{Duration, Instant};

use bevy::{
    app::SubApps,
    prelude::*,
    render::{
        RenderPlugin,
        error_handler::{RenderErrorHandler, RenderErrorPolicy},
        renderer::{RenderAdapter, RenderAdapterInfo, RenderInstance, RenderQueue},
        settings::RenderCreation,
        texture::{ManualTextureView, ManualTextureViews},
    },
    window::ExitCondition,
};
use nsh_core::JsonValue;
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, wgpu};

use crate::camera::{Focus, Framing};
use crate::graph::{Graph, Orbit, Snapshot, TARGET, Update};
use crate::picking::Request;

#[derive(Default)]
pub struct Scene {
    apps: Option<SubApps>,
    graph: Option<Graph>,
    pending: Option<Update>,
    snapshot: Snapshot,
    builder: crate::bvh::Builder,
    monitor: Monitor,
    invalid: Option<String>,
    hover: Option<Request>,
    click: Option<Request>,
    orbit: Option<Orbit>,
    focus: Option<Focus>,
    framing: Option<Framing>,
    view_dirty: bool,
    view_error: Option<String>,
    loading: bool,
    report: bool,
    settle_frames: u8,
    speed: f32,
    playing: bool,
    angle: f32,
    last: Option<Duration>,
    size: UVec2,
    failure: Option<String>,
}

#[derive(Resource)]
struct Failure(String);

// NSH 0.10.1 only exposes Device and Queue. Only use a separately enumerated
// adapter for capability queries. All actual GPU work uses NSH's device.
fn rendering(cx: &GpuContext<'_>) -> Result<RenderCreation, String> {
    let info = cx.device().adapter_info();
    if info.backend != wgpu::Backend::Dx12 {
        return Err(format!("nsh-bevy 需要 DX12，实际后端为 {:?}", info.backend));
    }
    let backend = wgpu::Backends::DX12;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    // SAFETY: only read adapter identity through live HAL guards. Do not
    // destroy, mutate or retain any native object from either guard.
    let luid = unsafe {
        cx.device()
            .as_hal::<wgpu::hal::api::Dx12>()
            .ok_or("无法取得 D3D12 设备")?
            .raw_device()
            .GetAdapterLuid()
    };
    let adapter = pollster::block_on(instance.enumerate_adapters(backend))
        .into_iter()
        .find(|a| {
            // SAFETY: GetDesc1 only queries the adapter while the guard is held.
            unsafe {
                a.as_hal::<wgpu::hal::api::Dx12>()
                    .and_then(|hal| hal.as_raw().GetDesc1().ok())
                    .is_some_and(|desc| desc.AdapterLuid == luid)
            }
        })
        .ok_or_else(|| format!("未找到匹配的 GPU：{}", info.name))?;
    log::info!(
        "NSH GPU: {} ({:?}), matched DXGI LUID",
        info.name,
        info.backend
    );
    Ok(RenderCreation::manual(
        cx.device().clone().into(),
        RenderQueue::new(cx.queue().clone()),
        RenderAdapterInfo::new(info),
        RenderAdapter::new(adapter),
        RenderInstance::new(instance),
    ))
}

impl GpuRenderer for Scene {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        let render_creation = match rendering(cx) {
            Ok(creation) => creation,
            Err(message) => {
                log::error!("{message}");
                self.failure = Some(message);
                return;
            }
        };
        let mut app = App::new();
        // No winit or pipelined rendering. Finish submission before NSH presents.
        let assets = match std::env::current_dir() {
            Ok(dir) => dir.join("assets"),
            Err(err) => {
                self.failure = Some(err.to_string());
                return;
            }
        };
        log::info!("Bevy asset root: {}", assets.display());
        app.add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().into_owned(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation,
                    synchronous_pipeline_compilation: true,
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::linear_rgb(0.047, 0.075, 0.135)));
        app.finish();
        app.cleanup();
        app.insert_resource(RenderErrorHandler(|error, world, _| {
            log::error!("Bevy renderer: {error:?}");
            world.insert_resource(Failure(format!("GPU 错误：{:?}", error.ty)));
            RenderErrorPolicy::StopRendering
        }));
        self.graph = Some(Graph::new(app.world_mut()));
        self.apps = Some(std::mem::take(app.sub_apps_mut()));
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        match name {
            "scene" => {
                let start = Instant::now();
                match self.snapshot.update(value.unwrap_or(&JsonValue::Null)) {
                    Ok(data) => {
                        self.monitor.decode_ms = start.elapsed().as_secs_f64() * 1000.;
                        self.pending = Some(data);
                        self.invalid = None;
                    }
                    Err(message) => {
                        self.invalid = Some(message);
                        self.pending = None;
                    }
                }
                self.report = true;
            }
            "hover" | "click" => {
                let request = value.filter(|v| !v.is_null()).and_then(|v| {
                    match serde_json::from_value(v.clone()) {
                        Ok(request) => Some(request),
                        Err(e) => {
                            log::warn!("Invalid pointer coordinates: {e}");
                            None
                        }
                    }
                });
                if name == "hover" {
                    self.hover = request;
                } else {
                    self.click = request;
                }
            }
            "focus" => {
                self.report = true;
                self.view_error = None;
                match serde_json::from_value::<Option<Focus>>(value.cloned().unwrap_or_default()) {
                    Ok(focus) => {
                        self.focus = focus;
                        if self.focus.is_none() {
                            self.framing = None;
                            self.view_dirty = true;
                        }
                    }
                    Err(e) => self.view_error = Some(format!("聚焦参数无效：{e}")),
                }
            }
            "orbit" => {
                match serde_json::from_value::<Option<Orbit>>(value.cloned().unwrap_or_default()) {
                    Ok(orbit) => {
                        self.orbit = orbit;
                        self.view_dirty = true;
                        if self.view_error.take().is_some() {
                            self.report = true;
                        }
                    }
                    Err(e) => {
                        self.view_error = Some(format!("OrbitControls 参数无效：{e}"));
                        self.view_dirty = false;
                        self.report = true;
                    }
                }
            }
            "profile" => self.monitor.configure(value),
            "speed" => {
                self.speed = value
                    .and_then(JsonValue::as_f64)
                    .unwrap_or(0.)
                    .clamp(-10., 10.) as f32;
                self.last = None;
            }
            "reset" => {
                self.angle = 0.;
                self.last = None;
            }
            _ => {}
        }
    }

    fn animating(&self) -> bool {
        self.failure.is_none()
            && self.invalid.is_none()
            && ((self.view_error.is_none() && self.monitor.active())
                || self.loading
                || self.playing
                || self.speed != 0.
                || self.settle_frames > 0)
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        if let Some(message) = &self.failure {
            frame.emit("fault", message.clone().into());
            return;
        }
        let started = Instant::now();
        let apps = self.apps.as_mut().expect("prepare initializes Bevy");
        let graph = self.graph.as_mut().expect("prepare initializes graph");
        let size = UVec2::new(frame.width(), frame.height());
        // Bevy extracts the camera, prepares meshes and queues PBR pipelines
        // across updates. Even a stationary canvas needs a short burst of
        // frames on startup, and a redraw after new assets or a resize.
        if self.size == UVec2::ZERO {
            self.settle_frames = 4;
        } else if self.settle_frames == 0 && (self.pending.is_some() || self.size != size) {
            // Do not restart an active burst: continuous edits still need progress events.
            self.settle_frames = 2;
        }
        self.settle_frames = self.settle_frames.saturating_sub(1);
        let world = apps.main.world_mut();
        if let Some(update) = self.pending.take() {
            let start = Instant::now();
            let previous = graph.count();
            graph.apply(world, update.scene);
            if update.interactive {
                for batch in graph.batches.values() {
                    batch.prewarm(&mut self.builder);
                }
            }
            if graph.count() < previous {
                self.settle_frames = self.settle_frames.max(5);
            }
            self.monitor
                .synced(start, update.changed, update.positions, update.full);
            frame.emit("synced", update.revision.into());
            self.view_dirty = true;
            self.loading = true;
        }
        if self.view_dirty {
            self.view_dirty = false;
            self.view_error = graph
                .set_view(world, self.orbit.as_ref(), self.framing)
                .err();
            if self.view_error.is_some() {
                self.report = true;
            }
        }
        if self.loading {
            let mut events = Vec::new();
            let state = graph.poll_models(world, &mut events);
            if !events.is_empty() {
                frame.emit("models", events.into());
            }
            match state {
                Ok(true) => {
                    self.loading = false;
                }
                Ok(false) => {
                    self.settle_frames = 4;
                }
                Err(e) => {
                    self.loading = false;
                    self.invalid = Some(e);
                    self.report = true;
                }
            }
        }
        // A frame target may be replaced even when its pixel size stays unchanged.
        world.resource_mut::<ManualTextureViews>().insert(
            TARGET,
            ManualTextureView {
                texture_view: frame.target().clone().into(),
                size,
                view_format: frame.format(),
            },
        );
        if self.invalid.is_none()
            && let Some(last) = self.last.replace(frame.time())
        {
            let dt = frame.time().saturating_sub(last).as_secs_f32().min(0.1);
            self.angle = (self.angle + dt * self.speed).rem_euclid(std::f32::consts::TAU);
        }
        graph.rotate(world, self.angle);
        self.monitor.begin_gpu(frame);
        apps.update();
        self.monitor.end_gpu(frame);
        self.playing = graph.playing(apps.main.world());
        if !self.loading
            && let Some(command) = self.focus.take()
        {
            match command.resolve(apps.main.world_mut(), graph.camera) {
                Ok(framing) => {
                    self.framing = Some(framing);
                    self.view_dirty = true;
                    self.settle_frames = self.settle_frames.max(2);
                }
                Err(e) => self.view_error = Some(e),
            }
        }
        if !self.loading && !self.view_dirty {
            for (kind, input) in [("hover", self.hover.take()), ("click", self.click.take())] {
                if let Some(request) = input {
                    let pick = Instant::now();
                    let hit = graph.pick(apps.main.world_mut(), &request, frame.scale());
                    self.monitor.pick_us = Some(pick.elapsed().as_secs_f64() * 1e6);
                    frame.emit(
                        "picked",
                        serde_json::json!({"seq":request.seq,"kind":kind,"hit":hit}),
                    );
                }
            }
        }
        if self.invalid.is_none()
            && self.view_error.is_none()
            && !apps.main.world().contains_resource::<Failure>()
        {
            let busy = self.loading || self.view_dirty || self.settle_frames > 0;
            let idle = !busy && !self.playing && self.speed == 0.;
            self.monitor
                .finish(frame, apps.main.world(), graph, started, busy, idle);
        } else {
            self.monitor.stop();
        }
        if let Some(error) = apps.main.world().get_resource::<Failure>() {
            self.failure = Some(error.0.clone());
            frame.emit("fault", error.0.clone().into());
        } else if self.report || self.size != size {
            self.size = size;
            self.report =
                self.settle_frames != 0 && self.invalid.is_none() && self.view_error.is_none();
            if self.report {
                return;
            }
            if let Some(message) = self.invalid.as_ref().or(self.view_error.as_ref()) {
                frame.emit("fault", message.clone().into());
            } else {
                frame.emit(
                    "rendered",
                    serde_json::json!({
                        "width":size.x, "height":size.y, "count":graph.count(),
                        "instanceCount":graph.instance_count(), "batchCount":graph.batch_count(),
                        "backend":format!("{:?}",frame.device().adapter_info().backend)
                    }),
                );
            }
        }
    }
}

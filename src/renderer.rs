use crate::{device::Connection, stats::Monitor};
use bevy::platform::time::Instant;
use nsh_gpu::GpuWaker;
use serde::Deserialize;
use std::time::Duration;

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
    connection: Option<Connection>,
    origin: Option<(wgpu::Device, wgpu::Adapter, wgpu::Instance)>,
    wake: Option<GpuWaker>,
    generation: u32,
    ready: bool,
    recover: u64,
    rebuild: bool,
    fault_sent: bool,
    apps: Option<SubApps>,
    graph: Option<Graph>,
    pending: Option<Update>,
    textures: crate::texture::Cache,
    snapshot: Snapshot,
    monitor: Monitor,
    inspect: bool,
    inspected: Option<Duration>,
    invalid: Option<String>,
    asset_failed: bool,
    anchors: Option<Vec<crate::projection::Anchor>>,
    projected: Option<JsonValue>,
    anchor_error: bool,
    hover: Option<Request>,
    click: Option<Request>,
    rays: Vec<crate::picking::RayRequest>,
    ray_error: bool,
    orbit: Option<Orbit>,
    focus: Option<Focus>,
    framing: Option<Framing>,
    view_dirty: bool,
    gesture: bool,
    view_error: Option<String>,
    loading: bool,
    preloading: bool,
    report: bool,
    settle_frames: u8,
    speed: f32,
    simulation: bool,
    playing: bool,
    angle: f32,
    last: Option<Duration>,
    size: UVec2,
    failure: Option<String>,
}

#[derive(Resource)]
struct Failure(String);

#[cfg(not(target_arch = "wasm32"))]
fn fallback_adapter(
    device: &wgpu::Device,
    instance: &wgpu::Instance,
    backends: wgpu::Backends,
    info: &wgpu::AdapterInfo,
) -> Result<wgpu::Adapter, String> {
    #[cfg(target_os = "windows")]
    if info.backend == wgpu::Backend::Dx12 {
        // SAFETY: only read adapter identity through live HAL guards. Do not
        // destroy, mutate or retain any native object from either guard.
        let luid = unsafe {
            device
                .as_hal::<wgpu::hal::api::Dx12>()
                .ok_or("Failed to acquire D3D12 device")?
                .raw_device()
                .GetAdapterLuid()
        };
        return pollster::block_on(instance.enumerate_adapters(backends))
            .into_iter()
            .find(|a| {
                // SAFETY: GetDesc1 only queries the adapter while the guard is held.
                unsafe {
                    a.as_hal::<wgpu::hal::api::Dx12>()
                        .and_then(|hal| hal.as_raw().GetDesc1().ok())
                        .is_some_and(|desc| desc.AdapterLuid == luid)
                }
            })
            .ok_or_else(|| format!("Matching GPU adapter not found: {}", info.name));
    }
    let _ = device;
    pollster::block_on(instance.enumerate_adapters(backends))
        .into_iter()
        .find(|a| a.get_info() == *info)
        .ok_or_else(|| format!("Matching GPU adapter not found: {}", info.name))
}

fn rendering(cx: &GpuContext<'_>) -> Result<RenderCreation, String> {
    let info = cx.device().adapter_info();
    if let (Some(adapter), Some(instance)) = (cx.adapter(), cx.instance()) {
        log::info!("NSH GPU: {} ({:?})", info.name, info.backend);
        return Ok(RenderCreation::manual(
            cx.device().clone().into(),
            RenderQueue::new(cx.queue().clone()),
            RenderAdapterInfo::new(info),
            RenderAdapter::new(adapter.clone()),
            RenderInstance::new(instance.clone()),
        ));
    }
    #[cfg(target_arch = "wasm32")]
    {
        Err("WebGPU renderer requires host-provided Adapter and Instance".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let backends = wgpu::Backends::from(info.backend);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            flags: wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = fallback_adapter(cx.device(), &instance, backends, &info)?;
        log::info!(
            "NSH GPU: {} ({:?}), matched fallback adapter",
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
}

impl Scene {
    fn initialize(&mut self, cx: &GpuContext<'_>) {
        let replacing = self.connection.is_some();
        if replacing {
            self.monitor.reset_device();
        }
        self.projected = None;
        self.inspected = None;
        self.textures = default();
        self.graph = None;
        self.apps = None;
        self.failure = None;
        self.fault_sent = false;
        self.ready = false;
        self.rebuild = false;
        self.last = None;
        self.size = UVec2::ZERO;
        self.playing = false;
        self.loading = false;
        self.preloading = false;
        if self.asset_failed {
            self.invalid = None;
            self.asset_failed = false;
        }
        if replacing {
            self.hover = None;
            self.click = None;
        }
        self.report = true;
        self.generation += 1;
        self.wake = Some(cx.waker());
        let connection = Connection::new(cx);
        let _active = connection.activate();
        self.connection = Some(connection);
        if self.connection.as_ref().unwrap().lost().is_some() {
            return;
        }
        if replacing && self.pending.is_none() {
            match self.snapshot.replay() {
                Ok(update) => self.pending = update,
                Err(e) => {
                    self.failure = Some(e);
                    return;
                }
            }
        }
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
        #[cfg(not(target_arch = "wasm32"))]
        let asset_root = match std::env::current_dir() {
            Ok(dir) => dir.join("assets").to_string_lossy().into_owned(),
            Err(err) => {
                self.failure = Some(err.to_string());
                return;
            }
        };
        #[cfg(target_arch = "wasm32")]
        let asset_root = "/assets".to_owned();
        log::info!("Bevy asset root: {asset_root}");
        // NSH waits for each submission. Limit per-frame scheduling overhead
        // without restricting background asset loading or BVH construction.
        let mut pools = TaskPoolPlugin::default();
        pools.task_pool_options.compute.max_threads = 1;
        app.add_plugins(
            DefaultPlugins
                .build()
                // NSH already owns the process logger.
                .disable::<bevy::log::LogPlugin>()
                .set(pools)
                .set(AssetPlugin {
                    file_path: asset_root,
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
        .init_resource::<crate::picking::SmallFaces>()
        .init_resource::<crate::tween::Active>()
        .add_systems(bevy::app::Update, crate::tween::advance)
        .add_systems(Last, crate::picking::track_small_faces)
        .insert_resource(ClearColor(Color::linear_rgb(0.047, 0.075, 0.135)));
        if self.simulation {
            app.add_plugins(crate::simulation::Simulation);
        }
        if let Err(message) = crate::extensions::install(&mut app) {
            self.failure = Some(message);
            return;
        }
        app.finish();
        self.connection.as_ref().unwrap().install();
        app.cleanup();
        app.insert_resource(RenderErrorHandler(|error, world, _| {
            log::error!("Bevy renderer: {error:?}");
            world.insert_resource(Failure(format!("GPU error: {:?}", error.ty)));
            RenderErrorPolicy::StopRendering
        }));
        self.graph = Some(Graph::new(app.world_mut()));
        self.apps = Some(std::mem::take(app.sub_apps_mut()));
    }

    fn fault(&mut self, frame: &mut GpuFrame) -> bool {
        let connection = self.connection.as_ref().unwrap();
        let lost = connection.lost();
        if let Some(message) = lost.or(connection.failure()) {
            if self.failure.as_ref() != Some(message) {
                self.fault_sent = false;
            }
            self.failure = Some(message.clone());
        }
        let Some(message) = &self.failure else {
            return false;
        };
        if !self.fault_sent {
            self.fault_sent = true;
            self.monitor.stop();
            frame.emit(
                "lifecycle",
                serde_json::json!({
                    "state":if lost.is_some(){"deviceLost"}else{"failed"},
                    "generation":self.generation,"message":message
                }),
            );
            frame.emit("fault", message.clone().into());
        }
        true
    }
}

impl GpuRenderer for Scene {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        // The host may deliver the first scene after prepare. Wait for its plugin
        // requirements so a plain canvas never starts a physics or particle world.
        self.wake = Some(cx.waker());
        if let (Some(adapter), Some(instance)) = (cx.adapter(), cx.instance()) {
            self.origin = Some((cx.device().clone(), adapter.clone(), instance.clone()));
        }
        if self.pending.is_some() {
            self.initialize(cx);
        }
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        match name {
            "scene" => {
                self.asset_failed = false;
                let start = Instant::now();
                match self.snapshot.update(value.unwrap_or(&JsonValue::Null)) {
                    Ok(data) => {
                        self.monitor.decode_ms = start.elapsed().as_secs_f64() * 1000.;
                        if !self.simulation && data.scene.extensions.needs_simulation() {
                            self.simulation = true;
                            // Bevy plugin registration closes at App::finish.
                            self.rebuild = self.apps.is_some();
                        }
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
            "rays" => {
                self.ray_error = false;
                match serde_json::from_value::<Vec<crate::picking::RayRequest>>(
                    value.cloned().unwrap_or_default(),
                ) {
                    Ok(rays) if rays.len() <= 128 => self.rays = rays,
                    _ => {
                        self.rays.clear();
                        self.ray_error = true;
                    }
                }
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
                    Err(e) => self.view_error = Some(format!("Invalid focus parameters: {e}")),
                }
            }
            "orbit" => {
                match serde_json::from_value::<Option<Orbit>>(value.cloned().unwrap_or_default()) {
                    Ok(orbit) => {
                        self.gesture = orbit.as_ref().is_some_and(Orbit::moved);
                        self.orbit = orbit;
                        self.view_dirty = true;
                        if self.view_error.take().is_some() {
                            self.report = true;
                        }
                    }
                    Err(e) => {
                        self.view_error = Some(format!("Invalid OrbitControls parameters: {e}"));
                        self.view_dirty = false;
                        self.report = true;
                    }
                }
            }
            "recover" => {
                let next = value.and_then(JsonValue::as_u64).unwrap_or_default();
                if next != self.recover
                    && next != 0
                    && (self.size != UVec2::ZERO || self.failure.is_some())
                {
                    self.rebuild = true;
                }
                self.recover = next;
            }
            "anchors" => {
                self.projected = None;
                self.anchors = None;
                self.anchor_error = false;
                if let Some(v) = value.filter(|v| !v.is_null()) {
                    match Vec::<crate::projection::Anchor>::deserialize(v) {
                        Ok(points) if points.len() <= 256 && points.iter().all(|a| a.valid()) => {
                            self.anchors = Some(points)
                        }
                        _ => {
                            self.anchor_error = true;
                        }
                    }
                }
            }
            "profile" => {
                self.inspect = value.is_some_and(|p| p["inspect"] == true);
                if !self.inspect {
                    self.inspected = None;
                }
                self.monitor.configure(value);
            }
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
                || self.pending.is_some()
                || self.rebuild
                || self.view_dirty
                || self.focus.is_some()
                || self.loading
                || self.preloading
                || self.playing
                || self.speed != 0.
                || self.settle_frames > 0)
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        self.render_frame(frame);
        #[cfg(target_arch = "wasm32")]
        if self.animating()
            && let Some(wake) = &self.wake
        {
            wake.wake();
        }
    }
}

impl Scene {
    fn render_frame(&mut self, frame: &mut GpuFrame<'_>) {
        let changed = self
            .connection
            .as_ref()
            .is_none_or(|c| !c.matches(frame.device()));
        if changed || self.rebuild {
            self.rebuild = false;
            if !changed && self.connection.as_ref().unwrap().lost().is_some() {
                self.fault(frame);
                return;
            }
            if self
                .origin
                .as_ref()
                .is_some_and(|(device, _, _)| !crate::device::same_device(device, frame.device()))
            {
                self.origin = None;
            }
            let origin = self.origin.clone();
            let mut cx = GpuContext::new(frame.device(), frame.queue());
            if let Some(wake) = self.wake.clone() {
                cx = cx.with_waker(wake);
            }
            if let Some((_, adapter, instance)) = &origin {
                cx = cx.with_origin(adapter, instance);
            }
            self.initialize(&cx);
            if self.generation > 1 {
                frame.emit(
                    "lifecycle",
                    serde_json::json!({"state":"recovering","generation":self.generation}),
                );
            }
        }
        if self.fault(frame) {
            return;
        }
        let _active = self.connection.as_ref().unwrap().activate();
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
        if self.pending.as_ref().is_some_and(|u| {
            !u.scene.effects.supported(
                frame
                    .device()
                    .limits()
                    .max_storage_textures_per_shader_stage,
            )
        }) {
            self.invalid =
                Some("Current GPU device does not meet SSAO storage texture requirements".into());
            self.pending = None;
            self.report = true;
        }
        let bound = if let Some(update) = self.pending.as_mut() {
            match update.scene.bind(&mut self.textures, world) {
                Ok(true) => true,
                Ok(false) => {
                    self.settle_frames = 5;
                    false
                }
                Err(message) => {
                    self.textures = default();
                    self.invalid = Some(message);
                    self.asset_failed = true;
                    self.pending = None;
                    self.report = true;
                    false
                }
            }
        } else {
            false
        };
        if bound && let Some(update) = self.pending.take() {
            if update.scene.environment_changed(graph) {
                self.settle_frames = self.settle_frames.max(6);
            }
            let start = Instant::now();
            let previous = graph.count();
            graph.apply(world, update.scene);
            self.preloading = !graph.preloads.is_empty();
            if update.interactive {
                for batch in graph.batches.values_mut() {
                    batch.prewarm();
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
                .set_view(
                    world,
                    self.orbit.as_ref(),
                    self.framing,
                    std::mem::take(&mut self.gesture),
                )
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
                    self.asset_failed = true;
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
        if self.preloading {
            let mut events = Vec::new();
            self.preloading = false;
            for preload in &mut graph.preloads {
                self.preloading |= preload.poll(apps.main.world(), &mut events);
            }
            if !events.is_empty() {
                frame.emit("assets", events.into());
            }
        }
        if let Some(error) = apps.main.world().get_resource::<Failure>() {
            self.failure = Some(error.0.clone());
        }
        let connection = self.connection.as_ref().unwrap();
        if self.failure.is_some() || connection.lost().is_some() || connection.failure().is_some() {
            self.fault(frame);
            return;
        }
        let was_playing = self.playing;
        self.playing = apps.main.world().resource::<crate::tween::Active>().0
            || apps
                .main
                .world()
                .get_resource::<crate::simulation::Active>()
                .is_some_and(|a| a.0)
            || graph.playing(apps.main.world());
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
            if std::mem::take(&mut self.anchor_error) {
                frame.emit(
                    "fault",
                    "Invalid label or LOD parameters (at most 256 combined)".into(),
                );
            }
            if let Some(points) = &self.anchors
                && let Some(view) = graph.project(apps.main.world_mut(), points, frame.scale())
                && self.projected.as_ref() != Some(&view)
            {
                frame.emit("projected", view.clone());
                self.projected = Some(view);
            }
            if std::mem::take(&mut self.ray_error) {
                frame.emit(
                    "fault",
                    "Invalid raycast request (at most 128 per batch)".into(),
                );
            }
            if !self.rays.is_empty() {
                let results: Vec<_> = self
                    .rays
                    .drain(..)
                    .map(|request| {
                        let hits = graph.raycast(apps.main.world_mut(), &request, frame.scale());
                        serde_json::json!({"seq":request.seq, "hits":hits})
                    })
                    .collect();
                frame.emit("rays", results.into());
            }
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
        if self.invalid.is_none() && self.view_error.is_none() {
            let busy = self.loading || self.preloading || self.view_dirty || self.settle_frames > 0;
            let idle = !busy && !self.playing && self.speed == 0.;
            if self.inspect
                && !busy
                && (self
                    .inspected
                    .is_none_or(|t| frame.time().saturating_sub(t) >= Duration::from_millis(150))
                    || (idle && (was_playing || self.report)))
            {
                self.inspected = Some(frame.time());
                frame.emit(
                    "inspected",
                    crate::simulation::inspect(apps.main.world_mut(), graph),
                );
            }
            self.monitor
                .finish(frame, apps.main.world(), graph, started, busy, idle);
        } else {
            self.monitor.stop();
        }
        if self.report || self.size != size {
            self.size = size;
            self.report =
                self.settle_frames != 0 && self.invalid.is_none() && self.view_error.is_none();
            if self.report {
                return;
            }
            if let Some(message) = self.invalid.as_ref().or(self.view_error.as_ref()) {
                frame.emit("fault", message.clone().into());
            } else {
                if !self.ready {
                    self.ready = true;
                    frame.emit(
                        "lifecycle",
                        serde_json::json!({"state":"ready","generation":self.generation}),
                    );
                }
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

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "recovery_test.rs"]
mod recovery_test;

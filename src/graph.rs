//! A snapshot is validated in full before touching any live entities.
use std::collections::{BTreeMap, BTreeSet};

use crate::animation::Playback;
use crate::camera::{Framing, Lens};
use crate::environment::{self, Decoration, Environment};
use crate::extensions::{Call, Requests, Slot};
use crate::geometry::{Draw, Geometry};
use crate::instances::{Batch, Instances};
use crate::model::{Model, Source};
use crate::nodes::{self, Override};
use crate::texture::{Cache, Panorama};
use crate::{material::Paint, picking::Target};
use bevy::{
    camera::{ManualTextureViewHandle, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    prelude::*,
};
use serde::Deserialize;

fn unit() -> [f32; 3] {
    [1.; 3]
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Local {
    parent: Option<u32>,
    #[serde(default)]
    position: [f32; 3],
    #[serde(default)]
    rotation: [f32; 3],
    #[serde(default = "unit")]
    scale: [f32; 3],
    pub(crate) transition: Option<crate::tween::Transition>,
}

impl Local {
    pub(crate) fn transform(&self, size: Vec3) -> Transform {
        let [x, y, z] = self.rotation;
        Transform {
            translation: self.position.into(),
            rotation: Quat::from_euler(EulerRot::XYZ, x, y, z),
            scale: Vec3::from(self.scale) * size,
        }
    }
    fn parent(&self, graph: &Graph) -> Entity {
        self.parent.map_or(graph.root, |id| graph.groups[&id])
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Orbit {
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: [f32; 2],
    min_distance: f32,
    max_distance: f32,
}

impl Orbit {
    pub fn moved(&self) -> bool {
        self.yaw != 0. || self.pitch != 0. || self.zoom != 0. || self.pan != [0.; 2]
    }

    pub fn pose(&self, eye: Vec3) -> Result<Transform, String> {
        let target = Vec3::from(self.target);
        let delta = eye - target;
        if !(0.01..=10000.).contains(&self.min_distance)
            || !(self.min_distance..=10000.).contains(&self.max_distance)
            || !target.is_finite()
            || delta.length() < 0.001
            || ![self.yaw, self.pitch, self.zoom, self.pan[0], self.pan[1]]
                .iter()
                .all(|x| x.is_finite())
        {
            return Err("Invalid OrbitControls target or distance range".into());
        }
        let radius = (delta.length() * self.zoom.exp()).clamp(self.min_distance, self.max_distance);
        let yaw = delta.x.atan2(delta.z) + self.yaw;
        let pitch = (delta.y.atan2(delta.x.hypot(delta.z)) + self.pitch).clamp(-1.56, 1.56);
        let orientation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
        let pan = Vec3::new(self.pan[0], self.pan[1], 0.) * delta.length();
        let center = target + orientation * pan;
        Ok(
            Transform::from_translation(center + orientation * Vec3::Z * radius)
                .with_rotation(orientation),
        )
    }
}

pub const TARGET: ManualTextureViewHandle = ManualTextureViewHandle(1);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    Box,
    Sphere,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    id: u32,
    shape: Shape,
    local: Local,
    size: [f32; 3],
    material: Paint,
    surface: Option<Call>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Node {
    Budget {
        spec: Budget,
    },
    Camera {
        #[serde(default)]
        lens: Lens,
        #[serde(default)]
        effects: crate::effects::Effects,
        position: [f32; 3],
    },
    Light {
        position: [f32; 3],
        illuminance: f32,
        #[serde(default)]
        shadows: bool,
        #[serde(default)]
        color: Option<String>,
    },
    Decor {
        spec: Decoration,
    },
    PostProcess {
        effect: Call,
    },
    Group {
        id: u32,
        local: Local,
        native: Option<Call>,
    },
    Model {
        id: u32,
        local: Local,
        source: Source,
        #[serde(default)]
        nodes: Vec<Override>,
        animation: Option<Playback>,
    },
    Geometry(Geometry),
    Panorama {
        spec: Panorama,
    },
    Solid(Solid),
    Batch(Batch),
    Preload(crate::preload::Preload),
}

#[derive(Debug)]
struct ModelSpec {
    id: u32,
    local: Local,
    source: Source,
    nodes: Vec<Override>,
    animation: Option<Playback>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Budget {
    instances: Option<usize>,
    models: Option<usize>,
    vertices: Option<usize>,
    textures: Option<usize>,
}

#[derive(Debug)]
pub struct SceneData {
    textures: usize,
    lens: Lens,
    eye: Vec3,
    pub(crate) effects: crate::effects::Effects,
    sun: Vec3,
    illuminance: f32,
    groups: Vec<(u32, Local)>,
    models: Vec<ModelSpec>,
    preloads: Vec<crate::preload::Preload>,
    pub(crate) extensions: Requests,
    shadows: bool,
    color: Color,
    decor: Vec<Decoration>,
    solids: Vec<Solid>,
    geometry: Vec<Geometry>,
    panorama: Option<Panorama>,
    batches: Vec<Batch>,
}

/// One acknowledged snapshot per canvas. Invalid patches cannot alter the baseline.
/// The Arc-backed position data stays in place for material and parent edits.
#[derive(Default)]
pub struct Snapshot {
    interactive: bool,
    revision: u64,
    nodes: BTreeMap<u32, Node>,
}

pub struct Update {
    pub scene: SceneData,
    pub revision: u64,
    pub changed: usize,
    pub positions: usize,
    pub full: bool,
    pub interactive: bool,
}

impl Snapshot {
    // Reuse the last validated declarations, including Arc-backed arrays,
    // without retaining any entities or GPU handles from the previous world.
    pub fn replay(&self) -> Result<Option<Update>, String> {
        if self.revision == 0 {
            return Ok(None);
        }
        Ok(Some(Update {
            scene: SceneData::validate(self.nodes.values().cloned())?,
            revision: self.revision,
            changed: self.nodes.len(),
            positions: 0,
            full: true,
            interactive: self.interactive,
        }))
    }

    pub fn update(&mut self, value: &serde_json::Value) -> Result<Update, String> {
        let revision = value["revision"].as_u64().ok_or("Missing scene revision")?;
        let base = value["base"].as_u64().ok_or("Missing base revision")?;
        if revision == 0 || (base != 0 && (base != self.revision || revision <= base)) {
            return Err("Scene patch base revision is stale".into());
        }
        let mut next = if base == 0 {
            BTreeMap::new()
        } else {
            self.nodes.clone()
        };
        let removed = value["removed"]
            .as_array()
            .ok_or("Missing removed node list")?;
        let changed = value["changed"]
            .as_array()
            .ok_or("Missing changed node list")?;
        let mut seen = BTreeSet::new();
        let mut positions = 0;
        for key in removed {
            let id = u32::deserialize(key).map_err(|_| "Invalid removed node key")?;
            if !seen.insert(id) || next.remove(&id).is_none() {
                return Err("Removed scene node does not exist".into());
            }
        }
        for entry in changed {
            let key = u32::deserialize(&entry["key"]).map_err(|_| "Invalid node key")?;
            if key == 0 || !seen.insert(key) {
                return Err("Duplicate or invalid node key".into());
            }
            let raw = &entry["node"];
            let mut node =
                Node::deserialize(raw).map_err(|e| format!("Invalid scene format: {e}"))?;
            if let Node::Batch(b) = &mut node {
                if let Some(Node::Batch(old)) = next.get(&key) {
                    b.inherit(old, raw);
                } else if raw.get("positions").is_none() {
                    return Err("Missing instance positions".into());
                }
                if raw.get("positions").is_some() {
                    b.validate_positions()?;
                }
                positions += b.transferred(raw);
            }
            if let Node::Geometry(g) = &mut node {
                if raw.get("data").is_none() {
                    let Some(Node::Geometry(old)) = next.get(&key) else {
                        return Err("Missing geometry data".into());
                    };
                    g.inherit(old);
                } else {
                    positions += g.positions();
                }
            }
            next.insert(key, node);
        }
        if next.len() > 1026 {
            return Err("Scene exceeds node limit".into());
        }
        let scene = SceneData::validate(next.values().cloned())?;
        self.interactive = value["interactive"] == true;
        self.nodes = next;
        self.revision = revision;
        Ok(Update {
            scene,
            revision,
            changed: changed.len() + removed.len(),
            positions,
            full: base == 0,
            interactive: self.interactive,
        })
    }
}

impl SceneData {
    pub fn bind(&mut self, cache: &mut Cache, world: &mut World) -> Result<bool, String> {
        self.extensions.prepare(world)?;
        cache.begin();
        cache.set_limit(self.textures);
        if let Some(map) = &mut self.panorama {
            map.bind(cache, world)?;
        }
        for s in &mut self.solids {
            s.material.bind(cache, world)?;
        }
        for g in &mut self.geometry {
            g.material.bind(cache, world)?;
        }
        for b in &mut self.batches {
            b.material.bind(cache, world)?;
        }
        for model in &mut self.models {
            for node in &mut model.nodes {
                if let Some(paint) = &mut node.material {
                    paint.bind(cache, world)?;
                }
            }
        }
        for preload in &mut self.preloads {
            preload.bind(cache, world)?;
        }
        Ok(cache.finish())
    }
    pub fn environment_changed(&self, graph: &Graph) -> bool {
        self.panorama != graph.panorama || self.effects != graph.effects
    }

    #[cfg(test)]
    pub fn parse(value: &serde_json::Value) -> Result<Self, String> {
        let nodes = value.as_array().ok_or("Scene must be an array of nodes")?;
        if nodes.len() > 1026 {
            return Err("Scene exceeds node limit".into());
        }
        let values = nodes
            .iter()
            .map(|v| Node::deserialize(v).map_err(|e| format!("Invalid scene format: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        for n in &values {
            if let Node::Batch(b) = n {
                b.validate_positions()?;
            }
        }
        Self::validate(values)
    }

    fn validate(nodes: impl IntoIterator<Item = Node>) -> Result<Self, String> {
        let mut budget = None;
        let mut effects = default();
        let mut lens = Lens::default();
        let mut eye = None;
        let mut light = None;
        let mut decor = Vec::new();
        let mut ids = BTreeSet::new();
        let mut solids = Vec::new();
        let mut geometry = Vec::new();
        let mut vertices = 0;
        let mut panorama = None;
        let mut batches = Vec::new();
        let mut instance_count = 0;
        let mut groups = Vec::new();
        let mut depths = BTreeMap::new();
        let mut models = Vec::new();
        let mut preloads = Vec::new();
        let mut extensions = Requests::default();
        for node in nodes {
            // The TSX registry inserts parents first. A single pass rejects missing
            // parents, cycles, non-group parents and excessive nesting.
            let spatial = match &node {
                Node::Batch(b) => Some((b.id, &b.local)),
                Node::Geometry(g) => Some((g.id, &g.local)),
                Node::Solid(s) => Some((s.id, &s.local)),
                Node::Group { id, local, .. } | Node::Model { id, local, .. } => Some((*id, local)),
                _ => None,
            };
            if let Some((id, local)) = spatial {
                if !ids.insert(id) {
                    return Err("Duplicate node ID".into());
                }
                if !local.position.iter().all(|v| v.abs() <= 10000.)
                    || !local.rotation.iter().all(|v| v.is_finite())
                    || !local
                        .scale
                        .iter()
                        .all(|v| (0.001..=1000.).contains(&v.abs()))
                {
                    return Err("Node position, rotation, or scale out of range".into());
                }
                if local
                    .transition
                    .is_some_and(|t| !(1..=60_000).contains(&t.duration_ms))
                {
                    return Err("Tween duration must be between 1 and 60000 ms".into());
                }
                let depth = match local.parent {
                    None => 0,
                    Some(parent) => *depths.get(&parent).ok_or("Parent group does not exist")?,
                };
                if matches!(node, Node::Group { .. }) {
                    if depth >= 32 {
                        return Err("Group nesting cannot exceed 32 levels".into());
                    }
                    depths.insert(id, depth + 1);
                }
            }
            match node {
                Node::Budget { spec } => {
                    if budget.replace(spec).is_some() {
                        return Err("Only one SceneBudget is allowed per canvas".into());
                    }
                }
                Node::Camera {
                    position,
                    lens: camera_lens,
                    effects: spec,
                } => {
                    camera_lens.validate()?;
                    lens = camera_lens;
                    spec.validate()?;
                    effects = spec;
                    if eye.replace(direction(position)?).is_some() {
                        return Err("Only one Camera3D is allowed per canvas".into());
                    }
                }
                Node::Light {
                    position,
                    illuminance,
                    shadows,
                    color,
                } => {
                    if !(0.0..=100_000.0).contains(&illuminance) {
                        return Err("Light illuminance out of range".into());
                    }
                    let color = match color {
                        Some(hex) => {
                            let c = crate::material::rgb(&hex)?;
                            Color::linear_rgb(c.red, c.green, c.blue)
                        }
                        None => Color::WHITE,
                    };
                    if light
                        .replace((direction(position)?, illuminance, shadows, color))
                        .is_some()
                    {
                        return Err("Only one DirectionalLight is allowed per canvas".into());
                    }
                }
                Node::Decor { spec } => decor.push(spec),
                Node::PostProcess { effect } => extensions.add(Slot::Camera, effect)?,
                Node::Group { id, local, native } => {
                    if let Some(call) = native {
                        extensions.add(Slot::Group(id), call)?;
                    }
                    groups.push((id, local));
                }
                Node::Model {
                    id,
                    local,
                    source,
                    nodes,
                    animation,
                } => {
                    source.validate()?;
                    nodes::validate(&nodes)?;
                    if let Some(a) = &animation {
                        a.validate()?;
                    }
                    models.push(ModelSpec {
                        id,
                        local,
                        source,
                        nodes,
                        animation,
                    });
                }
                Node::Preload(p) => {
                    if !ids.insert(p.id) {
                        return Err("Duplicate node ID".into());
                    }
                    p.validate()?;
                    if preloads.len() >= 64 {
                        return Err("At most 64 preloaded assets are allowed per canvas".into());
                    }
                    preloads.push(p);
                }
                Node::Batch(batch) => {
                    batch.validate()?;
                    vertices += batch.vertices();
                    instance_count += batch.positions.len();
                    if instance_count > 50000 {
                        return Err("At most 50000 batched instances are allowed per canvas".into());
                    }
                    batches.push(batch);
                }
                Node::Panorama { spec } => {
                    spec.validate()?;
                    if panorama.replace(spec).is_some() {
                        return Err("Only one EnvironmentMap is allowed per canvas".into());
                    }
                }
                Node::Geometry(mut g) => {
                    vertices += g.validate()?;
                    if let Some(call) = g.surface.take() {
                        extensions.add(Slot::Surface(g.id), call)?;
                    }
                    geometry.push(g);
                }
                Node::Solid(mut solid) => {
                    if let Some(call) = solid.surface.take() {
                        extensions.add(Slot::Surface(solid.id), call)?;
                    }
                    if !solid.size.iter().all(|n| (0.001..=1000.).contains(n)) {
                        return Err("Object position or size out of range".into());
                    }
                    solid.material.validate()?;
                    solids.push(solid);
                }
            }
        }
        if vertices > 300_000 {
            return Err("At most 300000 custom vertices are allowed per canvas".into());
        }
        if ids.len() > 1024 {
            return Err("At most 1024 spatial nodes are allowed per canvas".into());
        }
        let budget = budget.unwrap_or_default();
        if budget.models.is_some_and(|n| models.len() > n)
            || budget.vertices.is_some_and(|n| vertices > n)
            || budget.instances.is_some_and(|n| instance_count > n)
        {
            return Err(format!(
                "Scene budget exceeded: {} models, {} vertices, {} instances",
                models.len(),
                vertices,
                instance_count
            ));
        }
        environment::validate(&decor)?;
        let (sun, illuminance, shadows, color) =
            light.unwrap_or((Vec3::new(1.8, 6., 4.), 3100., false, Color::WHITE));
        Ok(Self {
            effects,
            lens,
            textures: budget.textures.unwrap_or(32).min(32),
            eye: eye.unwrap_or(Vec3::new(4.7, 3.7, 7.)),
            sun,
            shadows,
            color,
            decor,
            illuminance,
            solids,
            geometry,
            panorama,
            batches,
            groups,
            models,
            preloads,
            extensions,
        })
    }
}

fn direction(position: [f32; 3]) -> Result<Vec3, String> {
    let v = Vec3::from(position);
    if !v.is_finite() || !(0.1..=1000.).contains(&v.length()) || v.cross(Vec3::Y).length() < 0.001 {
        Err("Invalid camera or light position; avoid the Y axis".into())
    } else {
        Ok(v)
    }
}

struct Object {
    entity: Entity,
    material: Handle<StandardMaterial>,
    spec: Solid,
}

pub struct Graph {
    pub(crate) camera: Entity,
    lens: Lens,
    applied_lens: Option<(Lens, Option<f32>, f32)>,
    eye: Vec3,
    pub(crate) effects: crate::effects::Effects,
    pub(crate) groups: BTreeMap<u32, Entity>,
    models: BTreeMap<u32, Model>,
    pub preloads: Vec<crate::preload::Preload>,
    extensions: crate::extensions::Active,
    light: Entity,
    environment: Environment,
    pub(crate) root: Entity,
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    objects: BTreeMap<u32, Object>,
    geometry: BTreeMap<u32, Draw>,
    panorama: Option<Panorama>,
    pub(crate) batches: BTreeMap<u32, Instances>,
    rotation: f32,
    sun: Option<(Vec3, f32, bool, Color)>,
}

impl Graph {
    pub fn playing(&self, world: &World) -> bool {
        self.models.values().any(|m| m.player.running(world))
    }

    pub fn count(&self) -> usize {
        self.geometry.len() + self.objects.len() + self.models.len() + self.instance_count()
    }

    pub fn instance_count(&self) -> usize {
        self.batches.values().map(Instances::len).sum()
    }
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    pub fn new(world: &mut World) -> Self {
        let camera = world
            .spawn((
                Camera3d::default(),
                RenderTarget::TextureView(TARGET),
                Tonemapping::None,
                Msaa::Sample4,
                Transform::from_xyz(4.7, 3.7, 7.).looking_at(Vec3::ZERO, Vec3::Y),
            ))
            .id();
        let light = world
            .spawn((DirectionalLight::default(), Transform::default()))
            .id();
        let root = world
            .spawn((Transform::default(), Visibility::default()))
            .id();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut cube = Mesh::from(Cuboid::from_length(1.));
        let mut ball = Mesh::from(Sphere::new(0.5));
        cube.generate_tangents().expect("box UVs");
        ball.generate_tangents().expect("sphere UVs");
        let cube = meshes.add(cube);
        let ball = meshes.add(ball);
        Self {
            camera,
            lens: default(),
            applied_lens: None,
            effects: default(),
            eye: Vec3::new(4.7, 3.7, 7.),
            groups: BTreeMap::new(),
            models: BTreeMap::new(),
            preloads: Vec::new(),
            extensions: default(),
            light,
            root,
            cube,
            ball,
            objects: BTreeMap::new(),
            geometry: default(),
            panorama: None,
            batches: BTreeMap::new(),
            rotation: 0.,
            sun: None,
            environment: Environment::default(),
        }
    }

    pub fn poll_models(
        &mut self,
        world: &mut World,
        events: &mut Vec<serde_json::Value>,
    ) -> Result<bool, String> {
        let mut ready = true;
        let mut error = None;
        for (&id, model) in &mut self.models {
            match model.poll(world, id, events) {
                Ok(loaded) => ready &= loaded,
                Err(e) => {
                    error.get_or_insert(e);
                }
            }
        }
        if ready && let Some(e) = error {
            return Err(e);
        }
        Ok(ready)
    }

    pub fn set_view(
        &mut self,
        world: &mut World,
        orbit: Option<&Orbit>,
        framing: Option<Framing>,
        gesture: bool,
    ) -> Result<(), String> {
        let (eye, target) = if let Some(f) = framing {
            let initial = orbit.map_or(Vec3::ZERO, |o| o.target.into());
            (
                f.center + (self.eye - initial).normalize_or_zero() * f.distance,
                f.center,
            )
        } else {
            (self.eye, orbit.map_or(Vec3::ZERO, |o| o.target.into()))
        };
        let transform = match orbit {
            Some(orbit) => Orbit {
                target: target.to_array(),
                ..orbit.clone()
            }
            .pose(eye)?,
            None => Transform::from_translation(eye).looking_at(target, Vec3::Y),
        };
        let transition = self
            .applied_lens
            .and(self.lens.transition)
            .filter(|_| !gesture);
        let zoom = orbit.filter(|_| self.lens.orthographic).map_or(1., |o| {
            let distance = eye.distance(target);
            (distance * o.zoom.exp()).clamp(o.min_distance, o.max_distance) / distance
        });
        let key = (
            self.lens,
            framing.filter(|_| self.lens.orthographic).map(|f| f.height),
            zoom,
        );
        if self.applied_lens != Some(key) {
            world
                .entity_mut(self.camera)
                .insert(self.lens.projection(framing, zoom));
            self.applied_lens = Some(key);
        }
        crate::tween::sync(world, self.camera, None, transform, transition);
        Ok(())
    }

    pub fn rotate(&mut self, world: &mut World, angle: f32) {
        if self.rotation == angle {
            return;
        }
        self.rotation = angle;
        world
            .entity_mut(self.root)
            .insert(Transform::from_rotation(Quat::from_rotation_y(angle)));
    }

    pub fn apply(&mut self, world: &mut World, scene: SceneData) {
        let mut preloads = scene.preloads;
        for p in &mut preloads {
            if let Some(old) = self.preloads.iter().find(|old| old.id == p.id) {
                p.inherit(old);
            }
        }
        self.preloads = preloads;
        self.eye = scene.eye;
        self.lens = scene.lens;
        if self.effects != scene.effects {
            scene.effects.apply(world, self.camera);
            self.effects = scene.effects;
        }
        self.environment.apply(world, scene.decor);
        let sun = (scene.sun, scene.illuminance, scene.shadows, scene.color);
        if self.sun != Some(sun) {
            self.sun = Some(sun);
            world.entity_mut(self.light).insert((
                Transform::from_translation(scene.sun).looking_at(Vec3::ZERO, Vec3::Y),
                DirectionalLight {
                    illuminance: scene.illuminance,
                    color: scene.color,
                    shadow_maps_enabled: scene.shadows,
                    ..default()
                },
            ));
        }
        let mut old_groups = std::mem::take(&mut self.groups);
        for (id, local) in scene.groups {
            let entity = old_groups
                .remove(&id)
                .unwrap_or_else(|| world.spawn((Visibility::default(), Target(id))).id());
            let transform = local.transform(Vec3::ONE);
            let parent = local.parent(self);
            if !crate::simulation::keep_pose(world, entity, transform, parent) {
                crate::tween::sync(world, entity, parent, transform, local.transition);
            }
            self.groups.insert(id, entity);
        }
        let mut old_models = std::mem::take(&mut self.models);
        for ModelSpec {
            id,
            local,
            source,
            nodes,
            animation,
        } in scene.models
        {
            let transform = local.transform(Vec3::ONE);
            let parent = local.parent(self);
            let mut model = match old_models.remove(&id) {
                Some(old) if old.source == source => {
                    crate::tween::sync(world, old.entity, parent, transform, local.transition);
                    old
                }
                old => {
                    if let Some(old) = old {
                        world.despawn(old.entity);
                    }
                    Model::spawn(world, source, parent, transform)
                }
            };
            model.configure(nodes, animation);
            if world.get::<Target>(model.entity).is_none() {
                world.entity_mut(model.entity).insert(Target(id));
            }
            self.models.insert(id, model);
        }
        for old in old_models.into_values() {
            world.despawn(old.entity);
        }
        Panorama::apply(world, self.camera, &mut self.panorama, scene.panorama);
        let mut previous = std::mem::take(&mut self.geometry);
        for item in scene.geometry {
            let id = item.id;
            let parent = item.local.parent(self);
            let draw = Draw::sync(world, previous.remove(&id), parent, item);
            self.geometry.insert(id, draw);
        }
        Draw::remove_all(world, previous);
        let mut prior = std::mem::take(&mut self.batches);
        for batch in scene.batches {
            let id = batch.id;
            let mesh = match batch.shape {
                Shape::Box => &self.cube,
                Shape::Sphere => &self.ball,
            };
            let parent = batch.local.parent(self);
            let instances = Instances::update(world, prior.remove(&id), parent, mesh, batch);
            self.batches.insert(id, instances);
        }
        for removed in prior.into_values() {
            removed.remove(world);
        }
        let mut previous = std::mem::take(&mut self.objects);
        for spec in scene.solids {
            let id = spec.id;
            let mesh = match spec.shape {
                Shape::Box => &self.cube,
                Shape::Sphere => &self.ball,
            };
            let transform = spec.local.transform(spec.size.into());
            let parent = spec.local.parent(self);
            let object = if let Some(mut old) = previous.remove(&id) {
                if old.spec != spec {
                    if old.spec.material != spec.material {
                        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
                        *materials.get_mut(&old.material).expect("live material") =
                            spec.material.build();
                    }
                    if old.spec.local != spec.local
                        || old.spec.size != spec.size
                        || old.spec.shape != spec.shape
                    {
                        if old.spec.shape != spec.shape {
                            world.entity_mut(old.entity).insert(Mesh3d(mesh.clone()));
                        }
                        crate::tween::sync(
                            world,
                            old.entity,
                            parent,
                            transform,
                            spec.local.transition,
                        );
                    }
                    old.spec = spec;
                }
                old
            } else {
                let handle = world
                    .resource_mut::<Assets<StandardMaterial>>()
                    .add(spec.material.build());
                let entity = world
                    .spawn((
                        Mesh3d(mesh.clone()),
                        Target(id),
                        MeshMaterial3d(handle.clone()),
                        transform,
                        ChildOf(parent),
                    ))
                    .id();
                Object {
                    entity,
                    material: handle,
                    spec,
                }
            };
            self.objects.insert(id, object);
        }
        for object in previous.into_values() {
            world.despawn(object.entity);
            world
                .resource_mut::<Assets<StandardMaterial>>()
                .remove(object.material.id());
        }
        self.extensions
            .sync(world, scene.extensions, self.camera, |slot| match slot {
                Slot::Camera => self.camera,
                Slot::Group(id) => self.groups[&id],
                Slot::Surface(id) => self
                    .objects
                    .get(&id)
                    .map_or_else(|| self.geometry[&id].entity, |o| o.entity),
            });
        // Removing a group recursively removes its remaining descendants.
        for entity in old_groups.into_values() {
            if let Ok(group) = world.get_entity_mut(entity) {
                group.despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn solid(id: u32) -> serde_json::Value {
        json!({"type":"solid","id":id,"shape":"box","local":{},"size":[1,1,1],"material":{"color":"#2288ff","metalness":0,"roughness":0.55,"opacity":1}})
    }

    #[test]
    fn simulation_is_opt_in_and_has_one_gravity_source_per_canvas() {
        let group = |id, name: &str| json!({"type":"group","local":{},"id":id,"native":{"name":name,"params":{}}});
        assert!(
            !SceneData::parse(&json!([solid(1), group(2, "turntable")]))
                .unwrap()
                .extensions
                .needs_simulation()
        );
        #[cfg(feature = "physics")]
        {
            let physics = group(1, "physics");
            assert!(SceneData::parse(&json!([physics, group(2, "physics")])).is_err());
            for name in ["physics", "rigidBody"] {
                assert!(
                    SceneData::parse(&json!([group(1, name)]))
                        .unwrap()
                        .extensions
                        .needs_simulation()
                );
            }
        }
        #[cfg(not(feature = "physics"))]
        for name in ["physics", "rigidBody"] {
            let err = SceneData::parse(&json!([group(1, name)])).unwrap_err();
            assert!(err.contains("physics"));
        }
        #[cfg(feature = "particles")]
        {
            assert!(
                SceneData::parse(&json!([group(1, "particles")]))
                    .unwrap()
                    .extensions
                    .needs_simulation()
            );
            let emitters: Vec<_> = (1..=17).map(|id| group(id, "particles")).collect();
            assert!(SceneData::parse(&json!(emitters)).is_err());
        }
        #[cfg(not(feature = "particles"))]
        {
            let err = SceneData::parse(&json!([group(1, "particles")])).unwrap_err();
            assert!(err.contains("particles"));
        }
    }

    #[test]
    fn rejects_invalid_nodes_before_applying() {
        let mut bad = solid(1);
        bad["size"] = json!([1, 0, 1]);
        assert!(SceneData::parse(&json!([bad])).is_err());
        assert!(SceneData::parse(&json!([solid(1), solid(1)])).is_err());
        assert!(SceneData::parse(&json!([{"type":"camera","position":[0,1,0]}])).is_err());
        assert!(SceneData::parse(&json!([solid(3)])).is_ok());
    }

    #[test]
    fn updates_keep_entity_and_material_handles_and_remove_stale_nodes() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut graph = Graph::new(&mut world);
        graph.apply(
            &mut world,
            SceneData::parse(&json!([solid(1), solid(2)])).unwrap(),
        );
        let original = graph.objects[&1].entity;
        let handle = graph.objects[&1].material.clone();
        let removed = graph.objects[&2].entity;
        let mut updated = solid(1);
        updated["material"]["color"] = json!("#ff0000");
        updated["shape"] = json!("sphere");
        graph.apply(&mut world, SceneData::parse(&json!([updated])).unwrap());
        assert_eq!(graph.objects[&1].entity, original);
        assert_eq!(graph.objects[&1].material, handle);
        assert_eq!(world.get::<Mesh3d>(original).unwrap().0, graph.ball);
        assert_eq!(
            world
                .resource::<Assets<StandardMaterial>>()
                .get(&handle)
                .unwrap()
                .base_color,
            Color::linear_rgb(1., 0., 0.)
        );
        assert!(world.get_entity(removed).is_err());
    }

    #[test]
    fn nested_groups_transform_and_release_descendants() {
        let mut app = App::new();
        app.add_plugins(TransformPlugin);
        let world = app.world_mut();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut graph = Graph::new(world);
        let outer = json!({"type":"group","id":1,"local":{"position":[3,0,0],
            "rotation":[0,0,std::f32::consts::FRAC_PI_2],"scale":[2,2,2]}});
        let inside = json!({"type":"group","id":2,"local":{"parent":1,"position":[1,0,0]}});
        let mut child = solid(3);
        child["local"] = json!({"parent":2,"position":[0,1,0],"scale":[1,2,1]});
        graph.apply(
            world,
            SceneData::parse(&json!([outer, inside, child])).unwrap(),
        );
        app.update();
        let world = app.world_mut();
        let entity = graph.objects[&3].entity;
        let t = world.get::<GlobalTransform>(entity).unwrap();
        assert!(t.translation().abs_diff_eq(Vec3::new(1., 2., 0.), 0.0001));
        assert!(
            t.to_scale_rotation_translation()
                .0
                .abs_diff_eq(Vec3::new(2., 4., 2.), 0.0001)
        );
        let group = graph.groups[&2];
        graph.apply(world, SceneData::parse(&json!([solid(3)])).unwrap());
        assert_eq!(world.get::<ChildOf>(entity).unwrap().parent(), graph.root);
        assert!(world.get_entity(group).is_err());
        assert_eq!(graph.count(), 1);
    }

    #[test]
    fn rejects_orphan_cycles_and_singular_transforms() {
        let group = |id, parent| json!({"type":"group","id":id,"local":{"parent":parent}});
        assert!(SceneData::parse(&json!([group(1, 2), group(2, 1)])).is_err());
        assert!(SceneData::parse(&json!([solid(1), group(2, 1)])).is_err());
        let mut object = solid(1);
        object["local"] = json!({"scale":[1,0,1]});
        assert!(SceneData::parse(&json!([object])).is_err());
    }

    #[test]
    fn orbit_constrains_zoom_and_keeps_target_in_front() {
        let eye = Vec3::new(0., 0., 10.);
        let mut orbit = Orbit {
            target: [0.; 3],
            yaw: 0.,
            pitch: 0.,
            zoom: 0.,
            pan: [0.; 2],
            min_distance: 2.,
            max_distance: 15.,
        };
        assert_eq!(orbit.pose(eye).unwrap().translation, eye);
        orbit.yaw = std::f32::consts::FRAC_PI_2;
        orbit.zoom = 5.;
        let view = orbit.pose(eye).unwrap();
        assert!(view.translation.abs_diff_eq(Vec3::X * 15., 0.0001));
        orbit.zoom = -5.;
        orbit.pitch = 3.;
        let view = orbit.pose(eye).unwrap();
        assert!((view.translation.length() - 2.).abs() < 0.0001);
        assert!(view.translation.normalize().dot(*view.forward()) < -0.999);
        orbit.min_distance = 25.;
        assert!(orbit.pose(eye).is_err());
    }

    #[test]
    fn custom_instances_share_buffers_and_reject_invalid_deltas() {
        let mut snapshot = Snapshot::default();
        let mut b = solid(1);
        b["type"] = json!("batch");
        b["positions"] = json!([[0, 0, 0], [1, 0, 0]]);
        b["attributes"] = json!({"colors":["#0099FF","#FFFFFF"]});
        b["custom"] = json!(true);
        b["data"] = json!({"kind":"mesh","positions":[[0,0,0],[1,0,0],[0,1,0]]});
        let patch = |base, node: &serde_json::Value| json!({"base":base,"revision":base+1,"removed":[],"changed":[{"key":1,"node":node}]});
        let first = snapshot.update(&patch(0, &b)).unwrap();
        assert_eq!(first.positions, 5);
        for key in ["attributes", "positions", "data"] {
            b.as_object_mut().unwrap().remove(key);
        }
        for invalid in [
            json!([{"index":0},{"index":0}]),
            json!([{"index":2}]),
            json!([{"index":1,"scale":0}]),
            json!([{"index":0,"color":"invalid"}]),
        ] {
            b["updates"] = invalid;
            assert!(snapshot.update(&patch(1, &b)).is_err());
        }
        b["updates"] = json!([{"index":1,"position":[0,3,0]}]);
        let delta = snapshot.update(&patch(1, &b)).unwrap();
        assert_eq!(delta.positions, 1);
        assert_eq!(delta.scene.batches[0].vertices(), 3);
        b["attributes"] = json!({"colors":["#00FF00"]});
        assert!(snapshot.update(&patch(2, &b)).is_err());
        b["attributes"] = json!({});
        b["custom"] = json!(false);
        assert_eq!(
            snapshot.update(&patch(2, &b)).unwrap().scene.batches[0].vertices(),
            0
        );
    }

    #[test]
    fn patches_share_data_and_reject_stale_or_invalid_edits_atomically() {
        let mut snapshot = Snapshot::default();
        let mut batch = solid(1);
        batch["type"] = json!("batch");
        batch["positions"] = json!([[0, 1, 2], [3, 4, 5]]);
        let patch = |base, revision, node: &serde_json::Value| json!({"base":base,"revision":revision,"removed":[],"changed":[{"key":1,"node":node}]});
        let first = snapshot.update(&patch(0, 1, &batch)).unwrap();
        assert_eq!(first.positions, 2);
        batch.as_object_mut().unwrap().remove("positions");
        batch["material"]["color"] = json!("#ff0000");
        let second = snapshot.update(&patch(1, 2, &batch)).unwrap();
        assert_eq!(second.positions, 0);
        assert!(std::sync::Arc::ptr_eq(
            &first.scene.batches[0].positions,
            &second.scene.batches[0].positions
        ));
        assert!(snapshot.update(&patch(1, 3, &batch)).is_err());
        batch["size"] = json!([0, 1, 1]);
        assert!(snapshot.update(&patch(2, 3, &batch)).is_err());
        let empty = snapshot
            .update(&json!({"base":2,"revision":4,"removed":[1],"changed":[]}))
            .unwrap();
        assert!(empty.scene.batches.is_empty());
        assert!(snapshot.update(&patch(0, 5, &batch)).is_err());
    }

    #[test]
    #[ignore = "instance patch benchmark"]
    fn benchmark_instance_updates() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut graph = Graph::new(&mut world);
        let mut snapshot = Snapshot::default();
        let mut batch = solid(1);
        batch["type"] = json!("batch");
        const N: usize = 10_000;
        for sparse in [false, true] {
            let mut times = Vec::new();
            for i in 0..36 {
                let mut node = batch.clone();
                let y = i % 2;
                if sparse {
                    node["updates"] = json!([{"index":N-1,"position":[0,y,0]}]);
                } else {
                    node["positions"] = json!(vec![[0, 0, 0]; N]);
                    node["positions"][N - 1][1] = json!(y);
                }
                let base = snapshot.revision;
                let patch = json!({"base":base,"revision":base+1,"removed":[],"changed":[{"key":1,"node":node}]});
                let start = std::time::Instant::now();
                let update = snapshot.update(&patch).unwrap();
                assert_eq!(update.positions, if sparse { 1 } else { N });
                graph.apply(&mut world, update.scene);
                if i >= 5 {
                    times.push(start.elapsed());
                }
            }
            times.sort_unstable();
            println!(
                "sync instances={N} sparse={sparse} median_us={:.2} p95_us={:.2}",
                times[15].as_secs_f64() * 1e6,
                times[29].as_secs_f64() * 1e6
            );
        }
    }

    #[test]
    fn enforces_budget_before_acknowledging_updates() {
        let mut snap = Snapshot::default();
        let mut patch = json!({"base":0,"revision":1,"removed":[],"changed":[
            {"key":1,"node":{"type":"budget","spec":{"vertices":2}}},
            {"key":2,"node":{"type":"geometry","id":1,"local":{},"material":solid(1)["material"],
            "data":{"kind":"mesh","positions":[[0,0,0],[1,0,0],[0,1,0]]}}}]});
        assert!(snap.update(&patch).is_err());
        assert_eq!(snap.revision, 0);
        patch["changed"][0]["node"]["spec"]["vertices"] = json!(3);
        assert!(snap.update(&patch).is_ok());
    }

    #[test]
    fn geometry_patch_reuses_buffers_and_removal_reclaims_assets() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut graph = Graph::new(&mut world);
        let mut snapshot = Snapshot::default();
        let mut shape = json!({"type":"geometry","id":1,"local":{},"material":solid(1)["material"],
            "data":{"kind":"mesh","positions":[[0,0,0],[1,0,0],[0,1,0]]}});
        let patch = |base, revision, node: &serde_json::Value| json!({"base":base,"revision":revision,"removed":[],"changed":[{"key":1,"node":node}]});
        let scene = snapshot.update(&patch(0, 1, &shape)).unwrap();
        assert_eq!(scene.positions, 3);
        graph.apply(&mut world, scene.scene);
        let handle = world.query::<&Mesh3d>().single(&world).unwrap().0.clone();
        shape.as_object_mut().unwrap().remove("data");
        shape["material"]["map"] = json!("example.png");
        assert!(
            snapshot.update(&patch(1, 2, &shape)).is_err(),
            "missing UVs"
        );
        shape["material"] = solid(1)["material"].clone();
        shape["material"]["color"] = json!("#F39534");
        let delta = snapshot.update(&patch(1, 3, &shape)).unwrap();
        assert_eq!(delta.positions, 0);
        graph.apply(&mut world, delta.scene);
        assert_eq!(world.query::<&Mesh3d>().single(&world).unwrap().0, handle);
        let empty = snapshot
            .update(&json!({"base":3,"revision":4,"changed":[],"removed":[1]}))
            .unwrap();
        graph.apply(&mut world, empty.scene);
        assert_eq!(graph.count(), 0);
        assert!(!world.resource::<Assets<Mesh>>().contains(handle.id()));
        assert!(world.resource::<Assets<StandardMaterial>>().is_empty());
    }
}

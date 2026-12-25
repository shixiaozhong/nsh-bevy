//! Trusted native extensions. Each canvas builds its own registry and Bevy resources.
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::{
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::Tonemapping,
    },
    prelude::*,
    render::render_resource::TextureFormat,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{any::type_name, collections::BTreeMap, hash::Hash, sync::Mutex};

type PluginFactory = (&'static str, fn(&mut App));
static PLUGINS: Mutex<Vec<PluginFactory>> = Mutex::new(Vec::new());

/// Register in the native host before creating canvases. The plugin is rebuilt
/// for each new Bevy App, including after device replacement.
pub fn register_plugin<P: Plugin + Default>() -> Result<(), String> {
    let mut entries = PLUGINS.lock().map_err(|e| e.to_string())?;
    let name = type_name::<P>();
    if entries.iter().any(|entry| entry.0 == name) {
        return Err(format!("Plugin already registered: {name}"));
    }
    entries.push((name, |app| {
        app.add_plugins(P::default());
    }));
    Ok(())
}

pub(crate) fn install(app: &mut App) -> Result<(), String> {
    let plugins = PLUGINS.lock().map_err(|e| e.to_string())?.clone();
    app.add_plugins(crate::shaders::SceneMaterials);
    for (_, add) in plugins {
        add(app);
    }
    let catalog = app.world().resource::<Catalog>();
    if let Some(error) = &catalog.error {
        return Err(error.clone());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Kind {
    Component,
    Surface,
    Effect,
}

type Remove = Box<dyn FnOnce(&mut World, Entity) + Send + Sync>;
type Attach = Box<dyn FnOnce(&mut World, Entity) -> Remove + Send + Sync>;
type Factory = Box<dyn Fn(&Value) -> Result<Attach, String> + Send + Sync>;

#[derive(Resource, Default)]
struct Catalog {
    entries: BTreeMap<(Kind, String), Factory>,
    error: Option<String>,
}

pub(crate) fn define<P: DeserializeOwned + 'static, T: Send + Sync + 'static>(
    app: &mut App,
    kind: Kind,
    name: &str,
    parse: fn(P) -> Result<T, String>,
    attach: fn(&mut World, Entity, T) -> Remove,
) {
    let mut catalog = app.world_mut().get_resource_or_init::<Catalog>();
    let key = (kind, name.to_owned());
    if name.trim().is_empty() || name.len() > 96 || catalog.entries.contains_key(&key) {
        catalog.error = Some(format!("Invalid or duplicate extension name: {name}"));
        return;
    }
    catalog.entries.insert(
        key,
        Box::new(move |input| {
            let p = P::deserialize(input).map_err(|e| e.to_string())?;
            let value = parse(p)?;
            Ok(Box::new(move |world, entity| attach(world, entity, value)))
        }),
    );
}

fn insert<C: Component>(world: &mut World, entity: Entity, value: C) -> Remove {
    world.entity_mut(entity).insert(value);
    Box::new(remove::<C>)
}

fn remove<C: Component>(world: &mut World, entity: Entity) {
    if let Ok(mut e) = world.get_entity_mut(entity) {
        e.remove::<C>();
    }
}

/// Attach a plugin-owned component to the group created by NativeComponent.
/// The constructor runs before ECS changes and may reject invalid parameters.
pub fn register_component<P: DeserializeOwned + 'static, C: Component>(
    app: &mut App,
    name: &str,
    create: fn(P) -> Result<C, String>,
) {
    define(app, Kind::Component, name, create, insert::<C>);
}

/// Register a Bevy material and its typed uniform constructor.
pub fn register_material<P: DeserializeOwned + 'static, M: Material>(
    app: &mut App,
    name: &str,
    create: fn(P) -> Result<M, String>,
) where
    M::Data: Eq + Hash + Clone,
{
    if !app.is_plugin_added::<MaterialPlugin<M>>() {
        app.add_plugins(MaterialPlugin::<M>::default());
    }
    define(app, Kind::Surface, name, create, |world, entity, value| {
        if let Some(handle) = world.get::<MeshMaterial3d<M>>(entity).map(|m| m.0.clone())
            && let Some(mut asset) = world.resource_mut::<Assets<M>>().get_mut(&handle)
        {
            *asset = value;
            return Box::new(remove::<MeshMaterial3d<M>>);
        }
        let handle = world.resource_mut::<Assets<M>>().add(value);
        insert(world, entity, MeshMaterial3d(handle))
    });
}

/// Install the Bevy fullscreen pipeline and expose it to PostProcess.
pub fn register_post_process<P: DeserializeOwned + 'static, F: FullscreenMaterial>(
    app: &mut App,
    name: &str,
    create: fn(P) -> Result<F, String>,
) {
    if !app.is_plugin_added::<FullscreenMaterialPlugin<F>>() {
        app.add_plugins(FullscreenMaterialPlugin::<F>::default());
    }
    define(app, Kind::Effect, name, create, insert::<F>);
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Call {
    name: String,
    params: Value,
}

impl Call {
    pub fn is_screen(&self) -> bool {
        self.name == SCREEN
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Slot {
    Group(u32),
    Surface(u32),
    Camera,
}

impl Slot {
    fn kind(self) -> Kind {
        match self {
            Self::Group(_) => Kind::Component,
            Self::Surface(_) => Kind::Surface,
            Self::Camera => Kind::Effect,
        }
    }
}

#[derive(Default)]
pub(crate) struct Requests {
    calls: BTreeMap<Slot, Call>,
    prepared: BTreeMap<Slot, Attach>,
}

impl std::fmt::Debug for Requests {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.calls.fmt(f)
    }
}

impl Requests {
    pub fn needs_simulation(&self) -> bool {
        self.calls.iter().any(|(slot, call)| {
            matches!(slot, Slot::Group(_))
                && ((cfg!(feature = "physics")
                    && matches!(call.name.as_str(), "physics" | "rigidBody"))
                    || (cfg!(feature = "particles") && call.name == "particles"))
        })
    }

    pub fn add(&mut self, slot: Slot, call: Call) -> Result<(), String> {
        if slot.kind() == Kind::Component {
            #[cfg(not(feature = "physics"))]
            if matches!(call.name.as_str(), "physics" | "rigidBody") {
                return Err(
                    "The physics feature is disabled; enable nsh-bevy's physics feature in Cargo.toml".into(),
                );
            }
            #[cfg(not(feature = "particles"))]
            if call.name == "particles" {
                return Err(
                    "The particles feature is disabled; enable nsh-bevy's particles feature in Cargo.toml"
                        .into(),
                );
            }
            if matches!(call.name.as_str(), "physics" | "particles") {
                let limit = if call.name == "physics" { 1 } else { 16 };
                if self
                    .calls
                    .iter()
                    .filter(|(key, v)| key.kind() == Kind::Component && v.name == call.name)
                    .count()
                    >= limit
                {
                    return Err(format!("At most {limit} {} allowed per canvas", call.name));
                }
            }
        }
        if self.calls.insert(slot, call).is_some() {
            return Err("Only one PostProcess is allowed per canvas".into());
        }
        Ok(())
    }

    pub fn prepare(&mut self, world: &World) -> Result<(), String> {
        if self.calls.is_empty() || !self.prepared.is_empty() {
            return Ok(());
        }
        let catalog = world.resource::<Catalog>();
        let mut screens = 0;
        let mut prepared = BTreeMap::new();
        for (&slot, call) in &self.calls {
            if slot.kind() == Kind::Surface && call.name == SCREEN {
                screens += 1;
                if screens > 4 {
                    return Err("At most 4 RenderTextures are allowed per canvas".into());
                }
            }
            let factory = catalog
                .entries
                .get(&(slot.kind(), call.name.clone()))
                .ok_or_else(|| format!("Unregistered scene extension: {}", call.name))?;
            let attach = factory(&call.params)
                .map_err(|e| format!("Invalid {} parameters: {e}", call.name))?;
            prepared.insert(slot, attach);
        }
        self.prepared = prepared;
        Ok(())
    }
}

struct Applied {
    entity: Entity,
    call: Call,
    remove: Remove,
    standard: Option<MeshMaterial3d<StandardMaterial>>,
}

impl Applied {
    fn detach(self, world: &mut World) {
        (self.remove)(world, self.entity);
        if let Some(standard) = self.standard
            && let Ok(mut entity) = world.get_entity_mut(self.entity)
        {
            entity.insert(standard);
        }
    }
}

#[derive(Default)]
pub(crate) struct Active(BTreeMap<Slot, Applied>);

impl Active {
    pub fn sync(
        &mut self,
        world: &mut World,
        mut requests: Requests,
        camera: Entity,
        resolve: impl Fn(Slot) -> Entity,
    ) {
        if self.0.is_empty() && requests.calls.is_empty() {
            return;
        }
        let mut old = std::mem::take(&mut self.0);
        let had_screens = old
            .iter()
            .any(|(slot, a)| slot.kind() == Kind::Surface && a.call.is_screen());
        let mut screens = false;
        for (slot, call) in requests.calls {
            let entity = resolve(slot);
            let surface = slot.kind() == Kind::Surface;
            screens |= surface && call.name == SCREEN;
            let mut standard = None;
            if let Some(previous) = old.remove(&slot) {
                if previous.entity == entity && previous.call == call {
                    self.0.insert(slot, previous);
                    continue;
                }
                // Updating a registered material keeps the asset handle. A camera
                // move keeps its render target unless the requested size changed.
                if previous.entity == entity && previous.call.name == call.name {
                    standard = previous.standard;
                } else {
                    previous.detach(world);
                }
            }
            if surface && standard.is_none() {
                standard = world
                    .entity_mut(entity)
                    .take::<MeshMaterial3d<StandardMaterial>>();
            }
            let attach = requests
                .prepared
                .remove(&slot)
                .expect("validated scene extension");
            let remove = attach(world, entity);
            self.0.insert(
                slot,
                Applied {
                    entity,
                    call,
                    remove,
                    standard,
                },
            );
        }
        for dropped in old.into_values() {
            dropped.detach(world);
        }
        if screens != had_screens {
            let layers = world
                .get::<RenderLayers>(camera)
                .cloned()
                .unwrap_or_default();
            world.entity_mut(camera).insert(if screens {
                layers.with(SCREEN_LAYER)
            } else {
                layers.without(SCREEN_LAYER)
            });
        }
    }
}

// Only the main camera sees screens. All offscreen cameras draw layer zero,
// so a render texture can never sample itself or form a cycle with a peer.
const SCREEN_LAYER: usize = 1;
const SCREEN: &str = "renderTexture";

#[derive(Component)]
struct ScreenCamera {
    camera: Entity,
    size: UVec2,
}

fn remove_screen(world: &mut World, entity: Entity, camera: Entity) {
    world.despawn(camera);
    if let Ok(mut e) = world.get_entity_mut(entity) {
        e.remove::<(MeshMaterial3d<StandardMaterial>, RenderLayers, ScreenCamera)>();
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    position: [f32; 3],
    target: [f32; 3],
    width: u32,
    height: u32,
    fov: f32,
    background: String,
}

pub(crate) fn register_screen(app: &mut App) {
    define(
        app,
        Kind::Surface,
        SCREEN,
        |v: View| {
            if !(16..=1024).contains(&v.width)
                || !(16..=1024).contains(&v.height)
                || !(0.05..=3.).contains(&v.fov)
                || v.position
                    .iter()
                    .chain(&v.target)
                    .any(|n| !(n.abs() <= 10000. && n.is_finite()))
            {
                return Err(
                    "Size must be 16-1024, FOV 0.05-3 radians, and coordinates within +/-10000"
                        .into(),
                );
            }
            let pos = Vec3::from(v.position);
            let target = Vec3::from(v.target);
            if pos.distance_squared(target) < 1e-6 {
                return Err("Camera position cannot coincide with target".into());
            }
            let bg = Color::from(crate::material::rgb(&v.background)?);
            Ok((
                v,
                Transform::from_translation(pos).looking_at(target, Vec3::Y),
                bg,
            ))
        },
        |world, entity, (v, pose, bg)| {
            let size = UVec2::new(v.width, v.height);
            let projection = Projection::Perspective(PerspectiveProjection {
                fov: v.fov,
                ..default()
            });
            if let Some(screen) = world.get::<ScreenCamera>(entity) {
                let camera = screen.camera;
                if screen.size == size {
                    world.entity_mut(camera).insert((pose, projection));
                    world.get_mut::<Camera>(camera).unwrap().clear_color = bg.into();
                    return Box::new(move |world, entity| remove_screen(world, entity, camera));
                }
                remove_screen(world, entity, camera);
            }
            let image = Image::new_target_texture(
                v.width,
                v.height,
                TextureFormat::Rgba8Unorm,
                Some(TextureFormat::Rgba8UnormSrgb),
            );
            let handle = world.resource_mut::<Assets<Image>>().add(image);
            let camera = world
                .spawn((
                    Camera3d::default(),
                    Camera {
                        order: -1,
                        clear_color: bg.into(),
                        ..default()
                    },
                    projection,
                    RenderTarget::Image(handle.clone().into()),
                    pose,
                    Tonemapping::None,
                    Msaa::Off,
                ))
                .id();
            let material = world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(StandardMaterial {
                    base_color_texture: Some(handle),
                    unlit: true,
                    ..default()
                });
            world.entity_mut(entity).insert((
                MeshMaterial3d(material),
                RenderLayers::layer(SCREEN_LAYER),
                ScreenCamera { camera, size },
            ));
            Box::new(move |world, entity| remove_screen(world, entity, camera))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Component, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Level {
        value: u32,
    }

    #[derive(Default)]
    struct TestPlugin;
    impl Plugin for TestPlugin {
        fn build(&self, app: &mut App) {
            register_component(app, "test.level", |p: Level| {
                if p.value > 10 {
                    return Err("level out of range".into());
                }
                Ok(p)
            });
        }
    }

    fn request(name: &str, params: Value) -> Call {
        Call {
            name: name.into(),
            params,
        }
    }

    #[test]
    fn plugin_registration_and_component_updates_are_isolated() {
        register_plugin::<TestPlugin>().unwrap();
        assert!(register_plugin::<TestPlugin>().is_err());
        for _ in 0..2 {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<bevy::shader::Shader>();
            install(&mut app).unwrap();
            let world = app.world_mut();
            let camera = world.spawn_empty().id();
            let node = world.spawn_empty().id();
            let mut active = Active::default();
            for value in [2, 6] {
                let mut requests = Requests::default();
                requests
                    .add(
                        Slot::Group(1),
                        request("test.level", json!({"value":value})),
                    )
                    .unwrap();
                requests.prepare(world).unwrap();
                active.sync(world, requests, camera, |_| node);
                assert_eq!(world.get::<Level>(node).unwrap().value, value);
            }
            for bad in [
                request("unknown", json!({})),
                request("test.level", json!({"value":99})),
                request("test.level", json!({"other":2})),
            ] {
                let mut requests = Requests::default();
                requests.add(Slot::Group(1), bad).unwrap();
                assert!(requests.prepare(world).is_err());
                assert_eq!(world.get::<Level>(node).unwrap().value, 6);
            }
            active.sync(world, default(), camera, |_| node);
            assert!(world.get::<Level>(node).is_none());
        }
    }

    #[test]
    fn offscreen_target_is_bounded_reused_and_detached() {
        let mut app = App::new();
        register_screen(&mut app);
        let world = app.world_mut();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let camera = world.spawn_empty().id();
        let base = MeshMaterial3d::<StandardMaterial>::default();
        let node = world.spawn(base.clone()).id();
        let mut active = Active::default();
        let mut params = json!({"position":[0,0,5],"target":[0,0,0],"fov":0.8,"width":512,"height":512,"background":"#233756"});
        let plan = |count, p: &Value| {
            let mut requests = Requests::default();
            for i in 0..count {
                requests
                    .add(Slot::Surface(i), request(SCREEN, p.clone()))
                    .unwrap();
            }
            requests
        };
        for x in [0, 0, 1] {
            params["position"][0] = json!(x);
            let mut requests = plan(1, &params);
            requests.prepare(world).unwrap();
            active.sync(world, requests, camera, |_| node);
        }
        assert_eq!(world.resource::<Assets<Image>>().len(), 1);
        assert_eq!(world.query::<&Camera3d>().iter(world).count(), 1);
        assert!(
            !world
                .get::<RenderLayers>(node)
                .unwrap()
                .intersects(&RenderLayers::default())
        );
        assert!(plan(5, &params).prepare(world).is_err());
        params["width"] = json!(4096);
        assert!(plan(1, &params).prepare(world).is_err());
        active.sync(world, default(), camera, |_| node);
        assert_eq!(world.query::<&Camera3d>().iter(world).count(), 0);
        assert!(world.get::<RenderLayers>(node).is_none());
        assert_eq!(
            world
                .get::<MeshMaterial3d<StandardMaterial>>(node)
                .unwrap()
                .0,
            base.0
        );
    }
}

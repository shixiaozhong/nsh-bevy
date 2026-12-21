//! A snapshot is validated in full before touching any live entities.
use std::collections::{BTreeMap, BTreeSet};

use bevy::{
    camera::{ManualTextureViewHandle, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    prelude::*,
};
use serde::Deserialize;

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
    position: [f32; 3],
    size: [f32; 3],
    color: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Node {
    Camera {
        position: [f32; 3],
    },
    Light {
        position: [f32; 3],
        illuminance: f32,
    },
    Solid(Solid),
}

#[derive(Debug)]
pub struct SceneData {
    eye: Vec3,
    sun: Vec3,
    illuminance: f32,
    solids: Vec<Solid>,
}

impl SceneData {
    pub fn parse(value: &serde_json::Value) -> Result<Self, String> {
        let nodes = value.as_array().ok_or("场景必须是节点数组")?;
        if nodes.len() > 1026 {
            return Err("场景超过节点上限".into());
        }
        let mut eye = None;
        let mut light = None;
        let mut ids = BTreeSet::new();
        let mut solids = Vec::new();
        for v in nodes {
            let node = Node::deserialize(v).map_err(|e| format!("场景格式错误：{e}"))?;
            match node {
                Node::Camera { position } => {
                    if eye.replace(direction(position)?).is_some() {
                        return Err("仅支持一台相机".into());
                    }
                }
                Node::Light {
                    position,
                    illuminance,
                } => {
                    if !(0.0..=100_000.0).contains(&illuminance) {
                        return Err("灯光照度超出范围".into());
                    }
                    if light.replace((direction(position)?, illuminance)).is_some() {
                        return Err("仅支持一盏平行光".into());
                    }
                }
                Node::Solid(solid) => {
                    if !ids.insert(solid.id) {
                        return Err("模型 ID 重复".into());
                    }
                    if !solid.size.iter().all(|n| (0.001..=1000.).contains(n))
                        || !solid.position.iter().all(|n| n.abs() <= 10_000.)
                    {
                        return Err("模型位置或尺寸超出范围".into());
                    }
                    let color = solid.color.as_bytes();
                    if color.len() != 7
                        || color[0] != b'#'
                        || !color[1..].iter().all(u8::is_ascii_hexdigit)
                    {
                        return Err("颜色格式应为 #RRGGBB".into());
                    }
                    solids.push(solid);
                }
            }
        }
        if solids.len() > 1024 {
            return Err("最多支持 1024 个模型".into());
        }
        let (sun, illuminance) = light.unwrap_or((Vec3::new(1.8, 6., 4.), 3100.));
        Ok(Self {
            eye: eye.unwrap_or(Vec3::new(4.7, 3.7, 7.)),
            sun,
            illuminance,
            solids,
        })
    }
}

fn direction(position: [f32; 3]) -> Result<Vec3, String> {
    let v = Vec3::from(position);
    if !v.is_finite() || !(0.1..=1000.).contains(&v.length()) || v.cross(Vec3::Y).length() < 0.001 {
        Err("相机或灯光位置无效，请避开 Y 轴".into())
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
    camera: Entity,
    light: Entity,
    root: Entity,
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    objects: BTreeMap<u32, Object>,
}

impl Graph {
    pub fn count(&self) -> usize {
        self.objects.len()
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
        let cube = meshes.add(Cuboid::from_length(1.));
        let ball = meshes.add(Sphere::new(0.5));
        Self {
            camera,
            light,
            root,
            cube,
            ball,
            objects: BTreeMap::new(),
        }
    }

    pub fn rotate(&self, world: &mut World, angle: f32) {
        world
            .entity_mut(self.root)
            .insert(Transform::from_rotation(Quat::from_rotation_y(angle)));
    }

    pub fn apply(&mut self, world: &mut World, scene: SceneData) {
        world
            .entity_mut(self.camera)
            .insert(Transform::from_translation(scene.eye).looking_at(Vec3::ZERO, Vec3::Y));
        world.entity_mut(self.light).insert((
            Transform::from_translation(scene.sun).looking_at(Vec3::ZERO, Vec3::Y),
            DirectionalLight {
                illuminance: scene.illuminance,
                ..default()
            },
        ));
        let mut previous = std::mem::take(&mut self.objects);
        for spec in scene.solids {
            let id = spec.id;
            let mesh = match spec.shape {
                Shape::Box => &self.cube,
                Shape::Sphere => &self.ball,
            };
            let transform =
                Transform::from_translation(spec.position.into()).with_scale(spec.size.into());
            let object = if let Some(mut old) = previous.remove(&id) {
                if old.spec != spec {
                    if old.spec.color != spec.color {
                        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
                        *materials.get_mut(&old.material).expect("live material") =
                            material(&spec.color);
                    }
                    world
                        .entity_mut(old.entity)
                        .insert((Mesh3d(mesh.clone()), transform));
                    old.spec = spec;
                }
                old
            } else {
                let handle = world
                    .resource_mut::<Assets<StandardMaterial>>()
                    .add(material(&spec.color));
                let entity = world
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(handle.clone()),
                        transform,
                        ChildOf(self.root),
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
        }
    }
}

// The NSH output is an unorm surface. Tune the palette for this opaque demo.
fn material(hex: &str) -> StandardMaterial {
    let c = Srgba::hex(hex).expect("validated hex color");
    StandardMaterial {
        base_color: Color::linear_rgb(c.red, c.green, c.blue),
        emissive: LinearRgba::rgb(c.red * 0.35, c.green * 0.35, c.blue * 0.35),
        perceptual_roughness: 0.55,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn solid(id: u32) -> serde_json::Value {
        json!({"type":"solid","id":id,"shape":"box","position":[0,0,0],"size":[1,1,1],"color":"#2288ff"})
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
        updated["color"] = json!("#ff0000");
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
}

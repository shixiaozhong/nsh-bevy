//! Per-instance overrides. Shared glTF mesh and material assets are immutable.
use crate::material::Paint;
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Override {
    name: String,
    visible: Option<bool>,
    highlighted: Option<bool>,
    clip: Option<crate::section::Plane>,
    position: Option<[f32; 3]>,
    rotation: Option<[f32; 3]>,
    scale: Option<[f32; 3]>,
    pub(crate) material: Option<Paint>,
}

pub fn validate(items: &[Override]) -> Result<(), String> {
    let mut names = BTreeSet::new();
    for item in items {
        if item.name.is_empty() || !names.insert(&item.name) {
            return Err("ModelNode name is empty or duplicated".into());
        }
        if item
            .position
            .is_some_and(|v| v.iter().any(|x| x.abs() > 10000.))
            || item.rotation.is_some_and(|v| !Vec3::from(v).is_finite())
            || item
                .scale
                .is_some_and(|v| v.iter().any(|x| !(0.001..=1000.).contains(&x.abs())))
        {
            return Err(format!("Invalid ModelNode transform: {}", item.name));
        }
        if let Some(plane) = &item.clip {
            plane.equation()?;
        }
        if let Some(material) = &item.material {
            material.validate()?;
        }
    }
    Ok(())
}

struct Primitive {
    cut: crate::section::Cut,
    entity: Entity,
    original: Handle<StandardMaterial>,
    custom: Option<Handle<StandardMaterial>>,
}

struct Part {
    name: String,
    parent: Option<usize>,
    entity: Entity,
    original: Transform,
    meshes: Vec<Primitive>,
}

#[derive(Default)]
pub struct Parts(Vec<Part>);

impl Parts {
    pub fn read(world: &World, root: Entity) -> Self {
        // The loader inserts a synthetic scene root between the instance and its nodes.
        let children = |e| world.get::<Children>(e).into_iter().flat_map(|c| c.iter());
        let mut stack: Vec<_> = children(root)
            .flat_map(children)
            .map(|e| (e, None))
            .collect();
        stack.reverse();
        let mut parts = Vec::new();
        while let Some((entity, parent)) = stack.pop() {
            let Some(name) = world.get::<Name>(entity) else {
                continue;
            };
            let Some(original) = world.get::<Transform>(entity) else {
                continue;
            };
            let mut meshes = Vec::new();
            let start = stack.len();
            for child in children(entity) {
                if let Some(mesh) = world.get::<MeshMaterial3d<StandardMaterial>>(child) {
                    meshes.push(Primitive {
                        cut: default(),
                        entity: child,
                        original: mesh.0.clone(),
                        custom: None,
                    });
                } else if world.get::<Mesh3d>(child).is_none() {
                    stack.push((child, Some(parts.len())));
                }
            }
            stack[start..].reverse();
            parts.push(Part {
                entity,
                name: name.to_string(),
                parent,
                original: *original,
                meshes,
            });
        }
        Self(parts)
    }

    pub fn describe(&self) -> Vec<Value> {
        self.0
            .iter()
            .map(|p| {
                let t = p.original;
                let (x, y, z) = t.rotation.to_euler(EulerRot::XYZ);
                json!({"name":p.name, "parent":p.parent.map(|i| &self.0[i].name),
                "position":t.translation.to_array(), "rotation":[x,y,z], "scale":t.scale.to_array(),
                "meshCount":p.meshes.len()})
            })
            .collect()
    }

    pub fn apply(&mut self, world: &mut World, items: &[Override]) -> Result<(), String> {
        let by_name: BTreeMap<_, _> = items.iter().map(|i| (i.name.as_str(), i)).collect();
        let names: BTreeSet<_> = self.0.iter().map(|p| p.name.as_str()).collect();
        for name in by_name.keys() {
            if !names.contains(name) {
                return Err(format!("Model node not found: {name}"));
            }
        }
        let mut styles: Vec<(Option<&Paint>, bool)> = Vec::new();
        let mut planes: Vec<Option<Vec4>> = Vec::new();
        for part in &mut self.0 {
            let item = by_name.get(part.name.as_str()).copied();
            let mut t = part.original;
            if let Some(i) = item {
                if let Some(v) = i.position {
                    t.translation = v.into();
                }
                if let Some([x, y, z]) = i.rotation {
                    t.rotation = Quat::from_euler(EulerRot::XYZ, x, y, z);
                }
                if let Some(v) = i.scale {
                    t.scale = v.into();
                }
            }
            let visibility = if item.and_then(|i| i.visible) == Some(false) {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
            world.entity_mut(part.entity).insert((t, visibility));
            let (paint, highlight) = part.parent.map(|i| styles[i]).unwrap_or_default();
            let paint = item.and_then(|i| i.material.as_ref()).or(paint);
            let highlight = item.and_then(|i| i.highlighted).unwrap_or(highlight);
            styles.push((paint, highlight));
            let plane = if let Some(clip) = item.and_then(|i| i.clip.as_ref()) {
                Some(clip.equation()?)
            } else {
                part.parent
                    .and_then(|i| planes[i])
                    .map(|p| t.to_matrix().transpose() * p)
            };
            planes.push(plane);
            for mesh in &mut part.meshes {
                mesh.cut.apply(world, mesh.entity, plane)?;
                if paint.is_none() && !highlight && plane.is_none() {
                    if mesh.custom.take().is_some() {
                        world
                            .entity_mut(mesh.entity)
                            .insert(MeshMaterial3d(mesh.original.clone()));
                    }
                    continue;
                }
                let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
                let mut material = match paint {
                    Some(p) => p.build(),
                    None => materials
                        .get(&mesh.original)
                        .ok_or("Original material is not ready")?
                        .clone(),
                };
                if plane.is_some() {
                    material.double_sided = true;
                    material.cull_mode = None;
                }
                if highlight {
                    material.emissive = LinearRgba::rgb(0.34, 0.16, 0.008);
                    material.base_color =
                        Color::linear_rgba(1., 0.48, 0.04, material.base_color.alpha());
                    material.metallic = 0.12;
                }
                if let Some(handle) = &mesh.custom {
                    *materials
                        .get_mut(handle)
                        .ok_or("Instance material is no longer valid")? = material;
                } else {
                    let handle = materials.add(material);
                    mesh.custom = Some(handle.clone());
                    world.entity_mut(mesh.entity).insert(MeshMaterial3d(handle));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherited_overrides_are_isolated_and_removal_restores_the_import() {
        let mut world = World::new();
        world.init_resource::<Assets<StandardMaterial>>();
        let base = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let root = world.spawn_empty().id();
        let scene = world.spawn(ChildOf(root)).id();
        let motor = world
            .spawn((Name::new("Motor"), ChildOf(scene), Transform::IDENTITY))
            .id();
        let original = Transform::from_xyz(3., 2., 1.);
        let fan = world
            .spawn((Name::new("Fan"), ChildOf(motor), original))
            .id();
        let mesh = world
            .spawn((ChildOf(fan), MeshMaterial3d(base.clone())))
            .id();
        let other = world.spawn(MeshMaterial3d(base.clone())).id();
        let mut parts = Parts::read(&world, root);
        assert_eq!(parts.describe()[1]["parent"], "Motor");
        let items: Vec<Override> = serde_json::from_value(json!([
            {"name":"Motor","highlighted":true,"visible":false},
            {"name":"Fan","rotation":[0.1,0.2,0.3],"scale":[2,3,4]}
        ]))
        .unwrap();
        parts.apply(&mut world, &items).unwrap();
        assert_eq!(world.get::<Visibility>(motor), Some(&Visibility::Hidden));
        let t = world.get::<Transform>(fan).unwrap();
        assert_eq!(t.translation, original.translation);
        assert_eq!(t.scale, Vec3::new(2., 3., 4.));
        assert_ne!(t.rotation, original.rotation);
        let material = |world: &World, e| {
            world
                .get::<MeshMaterial3d<StandardMaterial>>(e)
                .unwrap()
                .0
                .clone()
        };
        assert_ne!(material(&world, mesh), base);
        assert_eq!(material(&world, other), base);
        assert_eq!(
            world
                .resource::<Assets<StandardMaterial>>()
                .get(&base)
                .unwrap()
                .emissive,
            StandardMaterial::default().emissive
        );
        parts.apply(&mut world, &[]).unwrap();
        assert_eq!(material(&world, mesh), base);
        assert_eq!(world.get::<Transform>(fan), Some(&original));
        assert_eq!(world.get::<Visibility>(motor), Some(&Visibility::Inherited));
    }

    #[test]
    fn invalid_node_overrides_are_rejected() {
        for input in [
            json!([{"name":"Motor"},{"name":"Motor"}]),
            json!([{"name":"Motor","scale":[0,1,1]}]),
        ] {
            let items: Vec<Override> = serde_json::from_value(input).unwrap();
            assert!(validate(&items).is_err());
        }
    }
}

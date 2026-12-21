//! Repeated meshes share their mesh and material handles for Bevy automatic batching.
//! A batch is one TSX target. Stable indices retain their entities across edits.
use crate::{
    graph::{Local, Shape},
    material::Paint,
    picking::Target,
};
use bevy::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub id: u32,
    pub local: Local,
    pub shape: Shape,
    pub positions: Vec<[f32; 3]>,
    size: [f32; 3],
    material: Paint,
}

impl Batch {
    pub fn validate(&self) -> Result<(), String> {
        if !self.size.iter().all(|n| (0.001..=1000.).contains(n))
            || self.positions.iter().flatten().any(|n| n.abs() > 10000.)
        {
            return Err("Instances 尺寸或位置超出范围".into());
        }
        self.material.validate()
    }

    fn transform(&self, index: usize) -> Transform {
        Transform::from_translation(self.positions[index].into()).with_scale(self.size.into())
    }
}

#[derive(Component)]
pub struct InstanceIndex(pub usize);

pub struct Instances {
    root: Entity,
    material: Handle<StandardMaterial>,
    children: Vec<Entity>,
    spec: Batch,
}

impl Instances {
    pub fn len(&self) -> usize {
        self.children.len()
    }

    pub fn remove(self, world: &mut World) {
        world.despawn(self.root);
    }

    pub fn update(
        world: &mut World,
        previous: Option<Self>,
        parent: Entity,
        mesh: &Handle<Mesh>,
        spec: Batch,
    ) -> Self {
        let (root, material, mut children) = match previous {
            Some(mut old) => {
                if old.spec.local != spec.local {
                    world
                        .entity_mut(old.root)
                        .insert((spec.local.transform(Vec3::ONE), ChildOf(parent)));
                }
                if old.spec.material != spec.material {
                    *world
                        .resource_mut::<Assets<StandardMaterial>>()
                        .get_mut(&old.material)
                        .expect("instance material") = spec.material.build();
                }
                if spec.positions == old.spec.positions
                    && spec.size == old.spec.size
                    && spec.shape == old.spec.shape
                {
                    old.spec = spec;
                    return old;
                }
                // Remove the highest indices first to preserve the retained prefix.
                if old.children.len() > spec.positions.len() {
                    let tail = old.children.split_off(spec.positions.len());
                    for entity in tail.into_iter().rev() {
                        world.despawn(entity);
                    }
                }
                for (i, &entity) in old.children.iter().enumerate() {
                    if old.spec.shape != spec.shape {
                        world.entity_mut(entity).insert(Mesh3d(mesh.clone()));
                    }
                    if old.spec.size != spec.size || old.spec.positions[i] != spec.positions[i] {
                        world.entity_mut(entity).insert(spec.transform(i));
                    }
                }
                (old.root, old.material, old.children)
            }
            None => {
                let root = world
                    .spawn((
                        spec.local.transform(Vec3::ONE),
                        ChildOf(parent),
                        Target(spec.id),
                        Visibility::default(),
                    ))
                    .id();
                let material = world
                    .resource_mut::<Assets<StandardMaterial>>()
                    .add(spec.material.build());
                (root, material, Vec::with_capacity(spec.positions.len()))
            }
        };
        for i in children.len()..spec.positions.len() {
            children.push(
                world
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        InstanceIndex(i),
                        spec.transform(i),
                        ChildOf(root),
                    ))
                    .id(),
            );
        }
        Self {
            root,
            material,
            children,
            spec,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reuses_handles_and_retained_indices() {
        let mut world = World::new();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<Mesh>>();
        let parent = world.spawn_empty().id();
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::from_length(1.));
        let spec = |n: usize| {
            serde_json::from_value::<Batch>(
                json!({"id":1,"local":{},"positions":vec![[0,1,0];n],"size":[1,1,1],"shape":"box",
            "material":{"color":"#20BDFF","opacity":1,"metalness":0,"roughness":0.4}}),
            )
            .unwrap()
        };
        let first = Instances::update(&mut world, None, parent, &mesh, spec(100));
        let keep = first.children[0];
        let removed = first.children[99];
        let handle = first.material.clone();
        let mut next = spec(5);
        next.positions[0][0] = 4.;
        next.material.color = "#990000".into();
        let second = Instances::update(&mut world, Some(first), parent, &mesh, next);
        assert_eq!(keep, second.children[0]);
        assert_eq!(world.get::<Transform>(keep).unwrap().translation.x, 4.);
        assert_eq!(handle, second.material);
        assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 1);
        assert!(world.get_entity(removed).is_err());
        second.remove(&mut world);
        assert!(world.get_entity(keep).is_err());
    }
}

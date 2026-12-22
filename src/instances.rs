//! Repeated meshes share their mesh and material handles for Bevy automatic batching.
//! A batch is one TSX target. Stable indices retain their entities across edits.
use crate::bvh::Index;
use crate::{
    graph::{Local, Shape},
    material::Paint,
    picking::Target,
};
use bevy::{prelude::*, shape::Aabb3d};
use bevy_tasks::{AsyncComputeTaskPool, Task};
use serde::Deserialize;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub id: u32,
    pub local: Local,
    pub shape: Shape,
    #[serde(default, deserialize_with = "positions")]
    pub positions: Arc<[[f32; 3]]>,
    size: [f32; 3],
    pub(crate) material: Paint,
}

fn positions<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Arc<[[f32; 3]]>, D::Error> {
    Vec::<[f32; 3]>::deserialize(de).map(Into::into)
}

impl Batch {
    pub fn validate_positions(&self) -> Result<(), String> {
        if self
            .positions
            .iter()
            .flatten()
            .any(|n| !n.is_finite() || n.abs() > 10000.)
        {
            return Err("Instances 坐标超出范围".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.size.iter().all(|n| (0.001..=1000.).contains(n)) {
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
    index: Arc<OnceLock<Index>>,
    prebuild: Option<Task<()>>,
}

impl Instances {
    pub fn len(&self) -> usize {
        self.children.len()
    }

    pub fn prewarm(&mut self) {
        if self.spec.positions.len() < 1000 || self.index.get().is_some() || self.prebuild.is_some()
        {
            return;
        }
        // Dropping a batch cancels queued work. A pick can still build the index first.
        let slot = Arc::downgrade(&self.index);
        let points = Arc::downgrade(&self.spec.positions);
        let size = self.spec.size;
        self.prebuild = Some(AsyncComputeTaskPool::get().spawn(async move {
            if let (Some(slot), Some(points)) = (slot.upgrade(), points.upgrade()) {
                slot.get_or_init(|| Index::build(&points, size));
            }
        }));
    }

    pub fn candidates(&self, world: &World, ray: Ray3d, out: &mut Vec<Entity>) {
        if self.spec.material.opacity == 0. || self.children.is_empty() {
            return;
        }
        let Some(pose) = world.get::<GlobalTransform>(self.root) else {
            return;
        };
        let m = pose.affine();
        if m.matrix3.determinant() == 0. {
            return;
        }
        let inv = m.inverse();
        let index = self
            .index
            .get_or_init(|| Index::build(&self.spec.positions, self.spec.size));
        // Reject other members of a hit leaf before looking up their ECS components.
        let half = Vec3::from(self.spec.size) * 0.5;
        index.visit(
            inv.transform_point3(ray.origin),
            inv.transform_vector3(*ray.direction),
            |i, local_ray| {
                let center = Vec3::from(self.spec.positions[i]);
                let pad = (center.abs() + Vec3::ONE) * 1e-6;
                if local_ray
                    .aabb_intersection_at(&Aabb3d::new(center, half + pad))
                    .is_some()
                {
                    out.push(self.children[i]);
                }
            },
        );
    }

    pub fn remove(self, world: &mut World) {
        world
            .resource_mut::<Assets<StandardMaterial>>()
            .remove(self.material.id());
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
                    crate::tween::sync(
                        world,
                        old.root,
                        parent,
                        spec.local.transform(Vec3::ONE),
                        spec.local.transition,
                    );
                }
                if old.spec.material != spec.material {
                    *world
                        .resource_mut::<Assets<StandardMaterial>>()
                        .get_mut(&old.material)
                        .expect("instance material") = spec.material.build();
                }
                if (Arc::ptr_eq(&spec.positions, &old.spec.positions)
                    || spec.positions == old.spec.positions)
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
            index: Arc::default(),
            prebuild: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reuses_handles_and_retained_indices() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let world = app.world_mut();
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
        let mut first = Instances::update(world, None, parent, &mesh, spec(1000));
        let keep = first.children[0];
        let removed = first.children[99];
        let handle = first.material.clone();
        first.prewarm();
        pollster::block_on(first.prebuild.take().unwrap());
        let mut tint = spec(1000);
        tint.material.color = "#bb0000".into();
        let first = Instances::update(world, Some(first), parent, &mesh, tint);
        assert!(first.index.get().is_some());
        let mut next = spec(5);
        Arc::make_mut(&mut next.positions)[0][0] = 4.;
        next.material.color = "#990000".into();
        let second = Instances::update(world, Some(first), parent, &mesh, next);
        assert!(second.index.get().is_none());
        assert_eq!(keep, second.children[0]);
        assert_eq!(world.get::<Transform>(keep).unwrap().translation.x, 4.);
        assert_eq!(handle, second.material);
        assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 1);
        assert!(world.get_entity(removed).is_err());
        second.remove(world);
        assert!(world.get_entity(keep).is_err());
        assert!(
            !world
                .resource::<Assets<StandardMaterial>>()
                .contains(handle.id())
        );
    }
}

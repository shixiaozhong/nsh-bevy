//! Repeated meshes share their mesh and material handles for Bevy automatic batching.
//! A batch is one TSX target. Stable indices retain their entities across edits.
use crate::bvh::Index;
use crate::{
    graph::{Local, Shape},
    material::Paint,
    picking::Target,
};
use bevy::{camera::primitives::MeshAabb, prelude::*, shape::Aabb3d};
use bevy_tasks::{AsyncComputeTaskPool, Task};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, OnceLock},
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum Scale {
    Uniform(f32),
    Axes([f32; 3]),
}

impl Scale {
    fn valid(self) -> bool {
        self.vector()
            .to_array()
            .iter()
            .all(|x| (0.001..=1000.).contains(&x.abs()))
    }

    fn vector(self) -> Vec3 {
        match self {
            Self::Uniform(n) => Vec3::splat(n),
            Self::Axes(v) => v.into(),
        }
    }
}

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Attributes {
    rotations: Option<Vec<[f32; 3]>>,
    scales: Option<Vec<Scale>>,
    colors: Option<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Edit {
    index: usize,
    position: Option<[f32; 3]>,
    rotation: Option<[f32; 3]>,
    scale: Option<Scale>,
    color: Option<String>,
}

impl Edit {
    fn spatial(&self) -> bool {
        self.position.is_some() || self.rotation.is_some() || self.scale.is_some()
    }
}

fn edits<'de, D: serde::Deserializer<'de>>(de: D) -> Result<BTreeMap<usize, Edit>, D::Error> {
    let mut result = BTreeMap::new();
    for edit in Vec::<Edit>::deserialize(de)? {
        if result.insert(edit.index, edit).is_some() {
            return Err(serde::de::Error::custom("Duplicate Instances update index"));
        }
    }
    Ok(result)
}

fn attributes<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Arc<Attributes>, D::Error> {
    // Immutable dense attributes are shared by subsequent patches. Check values once.
    let a = Attributes::deserialize(de)?;
    if a.scales.iter().flatten().any(|v| !v.valid())
        || a.rotations
            .iter()
            .flatten()
            .any(|r| !Vec3::from(*r).is_finite())
    {
        return Err(serde::de::Error::custom(
            "Invalid Instances rotation or scale",
        ));
    }
    for color in a.colors.iter().flatten() {
        crate::material::rgb(color).map_err(serde::de::Error::custom)?;
    }
    Ok(Arc::new(a))
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub id: u32,
    pub local: Local,
    pub shape: Shape,
    #[serde(default, deserialize_with = "positions")]
    pub positions: Arc<[[f32; 3]]>,
    #[serde(default, deserialize_with = "attributes")]
    attributes: Arc<Attributes>,
    #[serde(default, deserialize_with = "edits")]
    updates: BTreeMap<usize, Edit>,
    #[serde(default, deserialize_with = "crate::geometry::decode")]
    data: Option<Arc<crate::geometry::Buffer>>,
    #[serde(default)]
    custom: bool,
    size: [f32; 3],
    pub(crate) material: Paint,
}

fn positions<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Arc<[[f32; 3]]>, D::Error> {
    Vec::<[f32; 3]>::deserialize(de).map(Into::into)
}

impl Batch {
    pub fn inherit(&mut self, old: &Self, raw: &serde_json::Value) {
        if raw.get("positions").is_none() {
            self.positions = old.positions.clone();
        }
        if raw.get("attributes").is_none() {
            self.attributes = old.attributes.clone();
        }
        if self.custom && self.data.is_none() {
            self.data = old.data.clone();
        }
    }

    pub fn transferred(&self, raw: &serde_json::Value) -> usize {
        let base = if raw.get("positions").is_some() {
            self.positions.len()
        } else {
            0
        };
        let mesh = if raw.get("data").is_some() {
            self.data.as_ref().map_or(0, |d| d.positions)
        } else {
            0
        };
        base + mesh
            + self
                .updates
                .values()
                .filter(|e| e.position.is_some())
                .count()
    }

    pub fn vertices(&self) -> usize {
        self.data.as_ref().map_or(0, |d| d.vertices)
    }

    pub fn validate_positions(&self) -> Result<(), String> {
        if self
            .positions
            .iter()
            .flatten()
            .any(|n| !n.is_finite() || n.abs() > 10000.)
        {
            return Err("Instances positions out of range".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.size.iter().all(|n| (0.001..=1000.).contains(n)) {
            return Err("Instances size or position out of range".into());
        }
        if self.custom != self.data.is_some() {
            return Err("Instances custom geometry is missing or has an invalid kind".into());
        }
        if let Some(data) = &self.data
            && self.material.textured()
            && !data.mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0)
        {
            return Err("Mesh UVs are required when using textures".into());
        }
        let n = self.positions.len();
        let a = &self.attributes;
        if a.rotations.as_ref().is_some_and(|v| v.len() != n)
            || a.scales.as_ref().is_some_and(|v| v.len() != n)
            || a.colors.as_ref().is_some_and(|v| v.len() != n)
        {
            return Err(
                "Instances rotations, scales, and colors must match positions length".into(),
            );
        }
        for e in self.updates.values() {
            if e.index >= n
                || e.position
                    .is_some_and(|p| !p.iter().all(|x| x.abs() <= 10000.))
                || e.rotation.is_some_and(|r| !Vec3::from(r).is_finite())
                || e.scale.is_some_and(|v| !v.valid())
            {
                return Err(format!(
                    "Invalid Instances update index or transform: {}",
                    e.index
                ));
            }
            if let Some(c) = &e.color {
                crate::material::rgb(c)?;
            }
        }
        self.material.validate()
    }

    fn color(&self, i: usize) -> Option<&str> {
        self.updates
            .get(&i)
            .and_then(|e| e.color.as_deref())
            .or_else(|| self.attributes.colors.as_ref().map(|v| v[i].as_str()))
    }

    fn transform(&self, i: usize) -> Transform {
        let edit = self.updates.get(&i);
        let rotation = edit
            .and_then(|e| e.rotation)
            .or_else(|| self.attributes.rotations.as_ref().map(|v| v[i]));
        let scale = edit
            .and_then(|e| e.scale)
            .or_else(|| self.attributes.scales.as_ref().map(|v| v[i]));
        Transform {
            translation: edit
                .and_then(|e| e.position)
                .unwrap_or(self.positions[i])
                .into(),
            rotation: rotation.map_or(Quat::IDENTITY, |[x, y, z]| {
                Quat::from_euler(EulerRot::XYZ, x, y, z)
            }),
            scale: Vec3::from(self.size) * scale.map_or(Vec3::ONE, Scale::vector),
        }
    }

    // The shared BVH uses a conservative extent around each base position.
    // Sparse spatial overrides are tested separately and never invalidate it.
    fn extent(&self) -> Vec3 {
        let mut half = self
            .data
            .as_ref()
            .and_then(|d| d.mesh.get_aabb())
            .map_or(Vec3::splat(0.5), |a| {
                Vec3::from(a.center.abs() + a.half_extents)
            });
        half *= Vec3::from(self.size);
        if let Some(scales) = &self.attributes.scales {
            half *= scales
                .iter()
                .fold(Vec3::ZERO, |m, s| m.max(s.vector().abs()));
        }
        if self.attributes.rotations.is_some() {
            Vec3::splat(half.length())
        } else {
            half
        }
    }
}

#[derive(Component)]
pub struct InstanceIndex(pub usize);

pub struct Instances {
    root: Entity,
    material: Handle<StandardMaterial>,
    palette: HashMap<String, (Handle<StandardMaterial>, usize)>,
    mesh: Handle<Mesh>,
    extent: Vec3,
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
        let size = (self.extent * 2.).to_array();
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
            .get_or_init(|| Index::build(&self.spec.positions, (self.extent * 2.).to_array()));
        // Reject other members of a hit leaf before looking up their ECS components.
        let half = self.extent;
        for edit in self.spec.updates.values().filter(|e| e.spatial()) {
            out.push(self.children[edit.index]);
        }
        index.visit(
            inv.transform_point3(ray.origin),
            inv.transform_vector3(*ray.direction),
            |i, local_ray| {
                if !self.spec.updates.is_empty()
                    && self.spec.updates.get(&i).is_some_and(Edit::spatial)
                {
                    return;
                }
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
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        materials.remove(self.material.id());
        for (handle, _) in self.palette.into_values() {
            materials.remove(handle.id());
        }
        if self.spec.custom {
            world.resource_mut::<Assets<Mesh>>().remove(self.mesh.id());
        }
        world.despawn(self.root);
    }

    fn acquire(&mut self, world: &mut World, color: Option<&str>) -> Handle<StandardMaterial> {
        let Some(color) = color else {
            return self.material.clone();
        };
        if let Some((handle, count)) = self.palette.get_mut(color) {
            *count += 1;
            return handle.clone();
        }
        let mut paint = self.spec.material.clone();
        paint.color = color.to_owned();
        let handle = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(paint.build());
        self.palette.insert(color.to_owned(), (handle.clone(), 1));
        handle
    }

    fn release(&mut self, world: &mut World, color: Option<&str>) {
        let Some(color) = color else { return };
        let (handle, count) = self.palette.get_mut(color).expect("live instance color");
        *count -= 1;
        if *count == 0 {
            world
                .resource_mut::<Assets<StandardMaterial>>()
                .remove(handle.id());
            self.palette.remove(color);
        }
    }

    fn refresh(&mut self, world: &mut World, old: &Batch, i: usize, mesh_changed: bool) {
        let entity = self.children[i];
        if mesh_changed {
            world
                .entity_mut(entity)
                .insert(Mesh3d(self.mesh.clone()))
                .remove::<bevy::camera::primitives::Aabb>();
        }
        let transform = self.spec.transform(i);
        if old.transform(i) != transform {
            world.entity_mut(entity).insert(transform);
        }
        if old.color(i) != self.spec.color(i) {
            self.release(world, old.color(i));
            let color = self.spec.color(i).map(str::to_owned);
            let handle = self.acquire(world, color.as_deref());
            world.entity_mut(entity).insert(MeshMaterial3d(handle));
        }
    }

    pub fn update(
        world: &mut World,
        previous: Option<Self>,
        parent: Entity,
        mesh: &Handle<Mesh>,
        spec: Batch,
    ) -> Self {
        let make_mesh = |world: &mut World| {
            spec.data.as_ref().map_or_else(
                || mesh.clone(),
                |data| world.resource_mut::<Assets<Mesh>>().add(data.mesh.clone()),
            )
        };
        let mut batch = if let Some(mut batch) = previous {
            if batch.spec.local != spec.local {
                crate::tween::sync(
                    world,
                    batch.root,
                    parent,
                    spec.local.transform(Vec3::ONE),
                    spec.local.transition,
                );
            }
            if batch.spec.material != spec.material {
                let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
                *materials.get_mut(&batch.material).expect("live material") = spec.material.build();
                let mut paint = spec.material.clone();
                for (color, (handle, _)) in &batch.palette {
                    paint.color.clone_from(color);
                    *materials.get_mut(handle).expect("live instance color") = paint.build();
                }
            }
            let mesh_changed = match (&batch.spec.data, &spec.data) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                (None, None) => batch.spec.shape != spec.shape,
                _ => true,
            };
            if mesh_changed {
                if batch.spec.custom {
                    world.resource_mut::<Assets<Mesh>>().remove(batch.mesh.id());
                }
                batch.mesh = make_mesh(world);
            }
            let old = std::mem::replace(&mut batch.spec, spec);
            let spec = &batch.spec;
            let same_points =
                Arc::ptr_eq(&old.positions, &spec.positions) || old.positions == spec.positions;
            let same_attrs =
                Arc::ptr_eq(&old.attributes, &spec.attributes) || old.attributes == spec.attributes;
            if same_points && same_attrs && !mesh_changed && old.size == spec.size {
                // Overrides are declarative. A removed entry restores the base attributes.
                let changed: Vec<_> = old
                    .updates
                    .keys()
                    .chain(spec.updates.keys().filter(|i| !old.updates.contains_key(i)))
                    .filter(|i| old.updates.get(i) != spec.updates.get(i))
                    .copied()
                    .collect();
                for i in changed {
                    batch.refresh(world, &old, i, false);
                }
                return batch;
            }
            let extent = spec.extent();
            if !same_points || extent != batch.extent {
                batch.index = Arc::default();
                batch.prebuild = None;
                batch.extent = extent;
            }
            let len = spec.positions.len();
            while batch.children.len() > len {
                let entity = batch.children.pop().unwrap();
                batch.release(world, old.color(batch.children.len()));
                world.despawn(entity);
            }
            if same_attrs
                && old.updates.is_empty()
                && batch.spec.updates.is_empty()
                && !mesh_changed
                && old.size == batch.spec.size
            {
                // A replacement coordinate array can still have a large unchanged prefix.
                for (i, &entity) in batch.children.iter().enumerate() {
                    if old.positions[i] != batch.spec.positions[i] {
                        world.entity_mut(entity).insert(batch.spec.transform(i));
                    }
                }
            } else {
                for i in 0..batch.children.len() {
                    batch.refresh(world, &old, i, mesh_changed);
                }
            }
            batch
        } else {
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
            Self {
                root,
                material,
                palette: HashMap::new(),
                mesh: make_mesh(world),
                extent: spec.extent(),
                children: Vec::with_capacity(spec.positions.len()),
                spec,
                index: Arc::default(),
                prebuild: None,
            }
        };
        for i in batch.children.len()..batch.spec.positions.len() {
            let color = batch.spec.color(i).map(str::to_owned);
            let handle = batch.acquire(world, color.as_deref());
            let entity = world
                .spawn((
                    Mesh3d(batch.mesh.clone()),
                    MeshMaterial3d(handle),
                    InstanceIndex(i),
                    batch.spec.transform(i),
                    ChildOf(batch.root),
                ))
                .id();
            batch.children.push(entity);
        }
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn sparse_overrides_retain_mesh_index_and_palette_and_restore_defaults() {
        let mut world = World::new();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<Mesh>>();
        let parent = world.spawn_empty().id();
        let fallback = Handle::<Mesh>::default();
        let base: Batch = serde_json::from_value(json!({
            "id":1,"local":{},"shape":"box","size":[1,1,1],"positions":[[0,0,0],[5,0,0]],
            "material":{"color":"#20BDFF","opacity":1,"metalness":0,"roughness":0.4},
            "custom":true, "data":{"kind":"mesh","positions":[[2,0,0],[3,0,0],[2,1,0]]},
            "attributes":{"colors":["#123456","#123456"], "scales":[2,[1,2,1]],"rotations":[[0,0,1],[0,0,0]]}
        })).unwrap();
        base.validate().unwrap();
        let original = Instances::update(&mut world, None, parent, &fallback, base.clone());
        let entities = original.children.clone();
        let mesh = original.mesh.id();
        let index = original.index.clone();
        let pose = *world.get::<Transform>(entities[0]).unwrap();
        assert_eq!(pose.scale, Vec3::splat(2.));
        assert!(original.extent.y >= 6.);
        assert_eq!(original.palette["#123456"].1, 2);
        let mut changed = base.clone();
        changed.updates.insert(
            0,
            serde_json::from_value(json!({
                "index":0,"position":[-5,0,0],"color":"#FF5500","rotation":[0,0,0],"scale":0.25
            }))
            .unwrap(),
        );
        let moved = Instances::update(&mut world, Some(original), parent, &fallback, changed);
        assert_eq!(moved.children, entities);
        assert_eq!(moved.mesh.id(), mesh);
        assert!(Arc::ptr_eq(&index, &moved.index));
        assert_eq!(moved.palette["#123456"].1, 1);
        let orange = moved.palette["#FF5500"].0.id();
        assert_eq!(
            world.get::<Transform>(entities[0]).unwrap().translation.x,
            -5.
        );
        let restored = Instances::update(&mut world, Some(moved), parent, &fallback, base);
        assert!(
            !world
                .resource::<Assets<StandardMaterial>>()
                .contains(orange)
        );
        assert_eq!(world.get::<Transform>(entities[0]), Some(&pose));
        assert_eq!(restored.palette["#123456"].1, 2);
        restored.remove(&mut world);
        assert!(!world.resource::<Assets<Mesh>>().contains(mesh));
        assert!(world.resource::<Assets<StandardMaterial>>().is_empty());
    }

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

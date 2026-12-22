//! CPU picking in the camera and mesh transforms of the submitted frame.
use crate::graph::Graph;
use bevy::{camera::primitives::Aabb, mesh::PrimitiveTopology, prelude::*};
use serde::{Deserialize, Serialize};

#[derive(Component)]
pub struct Target(pub u32);

#[derive(Deserialize)]
pub struct Request {
    pub seq: u32,
    pub x: f32,
    pub y: f32,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    id: u32,
    node_name: Option<String>,
    instance_index: Option<usize>,
    position: [f32; 3],
    pub(crate) distance: f32,
}

impl Graph {
    pub fn pick(&self, world: &mut World, request: &Request, scale: f32) -> Option<Hit> {
        let camera = world.get::<Camera>(self.camera)?;
        let pose = world.get::<GlobalTransform>(self.camera)?;
        let eye = pose.translation();
        let pixel = Vec2::new(request.x, request.y) * scale;
        let viewport = camera.physical_viewport_size()?.as_vec2();
        if pixel.min_element() < 0. || pixel.cmpge(viewport).any() {
            return None;
        }
        let logical = pixel * camera.logical_viewport_size()? / viewport;
        let ray = camera.viewport_to_world(pose, logical).ok()?;
        let mut hit = self.cast_indexed(world, ray)?.0;
        hit.distance = eye.distance(hit.position.into());
        Some(hit)
    }
}

// The closest parent above the mesh carries the glTF node name. The TSX
// instance (not the shared mesh handle) owns event dispatch.
fn owner(world: &World, entity: Entity) -> Option<(u32, Option<String>)> {
    let mut current = entity;
    let mut name = None;
    loop {
        if let Some(target) = world.get::<Target>(current) {
            return Some((target.0, name));
        }
        current = world.get::<ChildOf>(current)?.parent();
        if name.is_none() {
            name = world.get::<Name>(current).map(|n| n.as_str().to_owned());
        }
    }
}

impl Graph {
    fn cast_indexed(&self, world: &mut World, ray: Ray3d) -> Option<(Hit, usize)> {
        let mut candidates = Vec::new();
        for batch in self.batches.values() {
            batch.candidates(world, ray, &mut candidates);
        }
        let hit =
            cast_filtered::<Without<crate::instances::InstanceIndex>>(world, ray, &candidates)?;
        Some((hit, candidates.len()))
    }
}
#[cfg(test)]
fn cast(world: &mut World, ray: Ray3d) -> Option<Hit> {
    cast_filtered::<()>(world, ray, &[])
}

fn cast_filtered<F: bevy::ecs::query::QueryFilter>(
    world: &mut World,
    ray: Ray3d,
    candidates: &[Entity],
) -> Option<Hit> {
    let mut query = world.query_filtered::<(
        Entity,
        &Mesh3d,
        &GlobalTransform,
        Option<&Aabb>,
        Option<&InheritedVisibility>,
        Option<&MeshMaterial3d<StandardMaterial>>,
    ), F>();
    let meshes = world.resource::<Assets<Mesh>>();
    let mut closest = f32::INFINITY;
    let mut result = None;
    for (entity, handle, pose, bounds, visible, material) in
        query.iter(world).chain(candidates.iter().filter_map(|&e| {
            Some((
                e,
                world.get::<Mesh3d>(e)?,
                world.get::<GlobalTransform>(e)?,
                world.get::<Aabb>(e),
                world.get::<InheritedVisibility>(e),
                world.get::<MeshMaterial3d<StandardMaterial>>(e),
            ))
        }))
    {
        if visible.is_some_and(|v| !v.get()) {
            continue;
        }
        let transform = pose.affine();
        if transform.matrix3.determinant() == 0.0 {
            continue;
        }
        let inverse = transform.inverse();
        let origin = inverse.transform_point3(ray.origin);
        // Leave the direction unnormalized: t stays in world units even for
        // nonuniformly scaled descendants of rotated groups.
        let dir = inverse.transform_vector3(*ray.direction);
        if let Some(bounds) = bounds
            && !overlaps(origin, dir, bounds, closest)
        {
            continue;
        }
        if let Some(material) =
            material.and_then(|m| world.resource::<Assets<StandardMaterial>>().get(&m.0))
            && material.base_color.alpha() == 0.0
        {
            continue;
        }
        let Some(mesh) = meshes.get(&handle.0) else {
            continue;
        };
        let Some(t) = nearest(mesh, origin, dir, closest) else {
            continue;
        };
        let Some((id, node_name)) = owner(world, entity) else {
            continue;
        };
        closest = t;
        result = Some(Hit {
            id,
            node_name,
            instance_index: world
                .get::<crate::instances::InstanceIndex>(entity)
                .map(|i| i.0),
            position: (ray.origin + *ray.direction * t).to_array(),
            distance: t,
        });
    }
    result
}

pub(crate) fn overlaps(o: Vec3, d: Vec3, b: &Aabb, mut far: f32) -> bool {
    let mut near = 0f32;
    for i in 0..3 {
        let (lo, hi) = (b.min()[i] - o[i], b.max()[i] - o[i]);
        if d[i] == 0. {
            if lo > 0. || hi < 0. {
                return false;
            }
        } else {
            let (a, z) = (lo / d[i], hi / d[i]);
            near = near.max(a.min(z));
            far = far.min(a.max(z));
            if near > far {
                return false;
            }
        }
    }
    true
}

fn nearest(mesh: &Mesh, origin: Vec3, dir: Vec3, limit: f32) -> Option<f32> {
    let mut best = limit;
    // Two-sided Möller–Trumbore. Broad-phase AABBs alone would hit empty
    // corners on spheres and gaps between parts of imported models.
    let mut test = |[a, b, c]: [Vec3; 3]| {
        let (u, v) = (b - a, c - a);
        let p = dir.cross(v);
        let det = u.dot(p);
        if det.abs() <= f32::EPSILON * u.length() * p.length() {
            return;
        }
        let offset = origin - a;
        let x = offset.dot(p) / det;
        if !(0.0..=1.).contains(&x) {
            return;
        }
        let q = offset.cross(u);
        let y = dir.dot(q) / det;
        if y < 0. || x + y > 1. {
            return;
        }
        let t = v.dot(q) / det;
        if t >= 0. && t < best {
            best = t;
        }
    };
    if let Ok(triangles) = mesh.triangles() {
        for tri in triangles {
            test(tri.vertices);
        }
    } else {
        // glTF can omit its index buffer.
        let points = mesh
            .try_attribute(Mesh::ATTRIBUTE_POSITION)
            .ok()?
            .as_float3()?;
        let stride = match mesh.primitive_topology() {
            PrimitiveTopology::TriangleList => 3,
            PrimitiveTopology::TriangleStrip => 1,
            _ => return None,
        };
        for p in points.windows(3).step_by(stride) {
            test([p[0].into(), p[1].into(), p[2].into()]);
        }
    }
    (best < limit).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_hit_respects_scaling_and_maps_imported_children() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        let cube = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::from_length(1.));
        let parent = world.spawn(Target(2)).id();
        let part = world.spawn((ChildOf(parent), Name::new("Motor"))).id();
        let near = GlobalTransform::from(
            Transform::from_xyz(0., 0., 2.).with_scale(Vec3::new(0.5, 1., 0.2)),
        );
        let far =
            GlobalTransform::from(Transform::from_xyz(0., 0., -2.).with_scale(Vec3::splat(3.)));
        world.spawn((
            Mesh3d(cube.clone()),
            near,
            ChildOf(part),
            InheritedVisibility::VISIBLE,
        ));
        world.spawn((Mesh3d(cube), far, Target(1), InheritedVisibility::VISIBLE));
        let hit = cast(&mut world, Ray3d::new(Vec3::Z * 5., Dir3::NEG_Z)).unwrap();
        assert_eq!(hit.id, 2);
        assert_eq!(hit.node_name.as_deref(), Some("Motor"));
        assert!((hit.position[2] - 2.1).abs() < 0.0001);
        assert!(cast(&mut world, Ray3d::new(Vec3::X * 5., Dir3::NEG_Z)).is_none());
    }

    #[test]
    fn sphere_corners_do_not_intercept_background() {
        let sphere = Mesh::from(Sphere::new(1.));
        assert!(nearest(&sphere, Vec3::new(0.9, 0.9, 3.), Vec3::NEG_Z, 10.).is_none());
        assert!(nearest(&sphere, Vec3::Z * 3., Vec3::NEG_Z, 10.).is_some());
    }

    fn field(count: usize) -> (World, Graph) {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut graph = Graph::new(&mut world);
        let positions: Vec<_> = (0..count)
            .map(|i| [(i % 100) as f32, 0., (i / 100) as f32])
            .collect();
        let scene=crate::graph::SceneData::parse(&serde_json::json!([{
            "type":"batch","id":1,"local":{},"shape":"box","positions":positions,
            "size":[0.8,0.8,0.8],"material":{"color":"#00ACDE","roughness":0.5,"opacity":1,"metalness":0}
        }])).unwrap();
        graph.apply(&mut world, scene);
        let mut q = world.query::<(Entity, &Transform, Option<&Mesh3d>)>();
        let entities: Vec<_> = q
            .iter(&world)
            .map(|(e, t, m)| (e, *t, m.is_some()))
            .collect();
        for (e, t, mesh) in entities {
            world
                .entity_mut(e)
                .insert((GlobalTransform::from(t), InheritedVisibility::VISIBLE));
            if mesh {
                world
                    .entity_mut(e)
                    .insert(Aabb::from_min_max(Vec3::splat(-0.5), Vec3::splat(0.5)));
            }
        }
        (world, graph)
    }

    #[test]
    #[ignore = "repeatable CPU ray benchmark, run with --ignored --nocapture"]
    fn benchmark_picking() {
        use std::time::Instant;
        for n in [1000, 10000, 50000] {
            let (mut world, graph) = field(n);
            let mut samples = Vec::new();
            let mut fast = Vec::new();
            let mut cold = 0.;
            for i in 0..41 {
                let index = i * 7919 % n;
                let x = (index % 100) as f32;
                let z = (index / 100) as f32;
                let ray = Ray3d::new(Vec3::new(x, 2., z), Dir3::NEG_Y);
                let start = Instant::now();
                let hit = cast(&mut world, ray).unwrap();
                let micros = start.elapsed().as_secs_f64() * 1e6;
                assert_eq!(hit.instance_index, Some(index));
                let start = Instant::now();
                let (indexed, visited) = graph.cast_indexed(&mut world, ray).unwrap();
                let elapsed = start.elapsed().as_secs_f64() * 1e6;
                assert_eq!(indexed.instance_index, hit.instance_index);
                assert!(visited < 64);
                if i > 0 {
                    samples.push(micros);
                    fast.push(elapsed);
                } else {
                    cold = elapsed;
                }
            }
            samples.sort_by(f64::total_cmp);
            fast.sort_by(f64::total_cmp);
            println!(
                "instances={n} linear_us={:.2} linear_p95={:.2} cold_us={cold:.2} indexed_us={:.2} indexed_p95={:.2}",
                samples[19], samples[37], fast[19], fast[37]
            );
        }
    }

    #[test]
    fn indexed_pick_matches_linear_under_rotation_and_nonuniform_scale() {
        let (mut world, graph) = field(1500);
        let tr = Transform::from_xyz(5., 3., -4.)
            .with_scale(Vec3::new(0.4, 2., 1.3))
            .with_rotation(Quat::from_rotation_y(0.7));
        let mut q = world.query::<(&Transform, &mut GlobalTransform)>();
        for (t, mut g) in q.iter_mut(&mut world) {
            *g = GlobalTransform::from(tr).mul_transform(*t);
        }
        for j in 0..41 {
            let eye = tr.transform_point(Vec3::new(j as f32 * 2.45, 3., j as f32 * 0.38));
            let ray = Ray3d::new(eye, Dir3::NEG_Y);
            let fast = graph
                .cast_indexed(&mut world, ray)
                .map(|(h, _)| h.instance_index);
            let slow = cast(&mut world, ray).map(|h| h.instance_index);
            assert_eq!(fast, slow);
        }
    }
}

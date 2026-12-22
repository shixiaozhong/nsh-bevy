//! CPU picking in the camera and mesh transforms of the submitted frame.
use crate::graph::Graph;
use bevy::{
    camera::primitives::Aabb,
    math::Affine3A,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    shape::{Aabb3d, RayCast3d},
};
use bevy_picking::mesh_picking::ray_cast::{Backfaces, RayMeshHit, ray_mesh_intersection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// Bevy 0.20 uses an absolute determinant threshold. Keep only the faces that
// can fall below it even head-on. A small face may occlude a regular hit.
#[derive(Resource, Default)]
pub(crate) struct SmallFaces(HashMap<AssetId<Mesh>, Vec<[Vec3; 3]>>);

pub(crate) fn track_small_faces(
    mut events: MessageReader<AssetEvent<Mesh>>,
    meshes: Res<Assets<Mesh>>,
    mut cache: ResMut<SmallFaces>,
) {
    for event in events.read() {
        let id = match *event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => id,
            AssetEvent::Removed { id } => {
                cache.0.remove(&id);
                continue;
            }
            _ => continue,
        };
        cache.0.remove(&id);
        let Some(mesh) = meshes.get(id) else { continue };
        let mut record = |[a, b, c]: [Vec3; 3]| {
            let area_sq = (b - a).cross(c - a).length_squared();
            if area_sq > 0. && area_sq <= f32::EPSILON * f32::EPSILON {
                cache.0.entry(id).or_default().push([a, b, c]);
            }
        };
        if let Ok(triangles) = mesh.triangles() {
            triangles.for_each(|tri| record(tri.vertices));
        } else if let Ok(None) = mesh.try_indices_option()
            && let Ok(positions) = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION)
            && let Some(points) = positions.as_float3()
        {
            let step = match mesh.primitive_topology() {
                PrimitiveTopology::TriangleList => 3,
                PrimitiveTopology::TriangleStrip => 1,
                _ => continue,
            };
            for tri in points.array_windows::<3>().step_by(step) {
                record(tri.map(Vec3::from));
            }
        }
    }
}

#[derive(Component)]
pub struct Target(pub u32);

// The absolute linear part projects the half extents even for rotated,
// mirrored and non-uniformly scaled descendants.
pub(crate) fn world_bounds(transform: &Affine3A, bounds: &Aabb) -> Aabb3d {
    Aabb3d::new(
        transform.transform_point3a(bounds.center),
        transform.matrix3.abs() * bounds.half_extents,
    )
}

#[derive(Deserialize)]
pub struct Request {
    pub seq: u32,
    pub x: f32,
    pub y: f32,
}

#[derive(Deserialize)]
pub struct RayRequest {
    pub seq: u32,
    all: bool,
    ray: RaySource,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RaySource {
    Screen([f32; 2]),
    World {
        origin: [f32; 3],
        direction: [f32; 3],
    },
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    id: u32,
    node_name: Option<String>,
    instance_index: Option<usize>,
    pub(crate) position: [f32; 3],
    normal: [f32; 3],
    uv: Option<[f32; 2]>,
    pub(crate) distance: f32,
}

impl Graph {
    fn screen_ray(&self, world: &World, xy: [f32; 2], scale: f32) -> Option<(Ray3d, Vec3)> {
        let camera = world.get::<Camera>(self.camera)?;
        let pose = world.get::<GlobalTransform>(self.camera)?;
        let eye = pose.translation();
        let pixel = Vec2::from(xy) * scale;
        let viewport = camera.physical_viewport_size()?.as_vec2();
        if pixel.min_element() < 0. || pixel.cmpge(viewport).any() {
            return None;
        }
        let logical = pixel * camera.logical_viewport_size()? / viewport;
        Some((camera.viewport_to_world(pose, logical).ok()?, eye))
    }

    pub fn pick(&self, world: &mut World, request: &Request, scale: f32) -> Option<Hit> {
        let (ray, eye) = self.screen_ray(world, [request.x, request.y], scale)?;
        let mut hit = self.cast_indexed(world, ray)?.0;
        if !self.within_far_plane(world, &hit) {
            return None;
        }
        hit.distance = eye.distance(hit.position.into());
        Some(hit)
    }

    fn within_far_plane(&self, world: &World, hit: &Hit) -> bool {
        let pose = world.get::<GlobalTransform>(self.camera).unwrap();
        let projection = world.get::<Projection>(self.camera).unwrap();
        (Vec3::from(hit.position) - pose.translation()).dot(*pose.forward()) <= projection.far()
    }

    pub fn raycast(&self, world: &mut World, request: &RayRequest, scale: f32) -> Vec<Hit> {
        let source = match request.ray {
            RaySource::Screen(xy) => self.screen_ray(world, xy, scale),
            RaySource::World { origin, direction } => {
                let origin = Vec3::from(origin);
                Dir3::new(direction.into())
                    .ok()
                    .map(|dir| (Ray3d::new(origin, dir), origin))
            }
        };
        let Some((ray, origin)) = source else {
            return Vec::new();
        };
        let mut hits = if request.all {
            let candidates = self.candidates(world, ray);
            let mut hits = Vec::new();
            cast_filtered::<Without<crate::instances::InstanceIndex>>(
                world,
                ray,
                &candidates,
                Some(&mut hits),
            );
            hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
            hits
        } else {
            self.cast_indexed(world, ray)
                .map(|(h, _)| h)
                .into_iter()
                .collect()
        };
        if matches!(request.ray, RaySource::Screen(_)) {
            hits.retain(|hit| self.within_far_plane(world, hit));
        }
        for hit in &mut hits {
            hit.distance = origin.distance(hit.position.into());
        }
        hits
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
    fn candidates(&self, world: &World, ray: Ray3d) -> Vec<Entity> {
        let mut candidates = Vec::new();
        for batch in self.batches.values() {
            batch.candidates(world, ray, &mut candidates);
        }
        candidates
    }
    fn cast_indexed(&self, world: &mut World, ray: Ray3d) -> Option<(Hit, usize)> {
        let candidates = self.candidates(world, ray);
        let hit = cast_filtered::<Without<crate::instances::InstanceIndex>>(
            world,
            ray,
            &candidates,
            None,
        )?;
        Some((hit, candidates.len()))
    }
}
#[cfg(test)]
fn cast(world: &mut World, ray: Ray3d) -> Option<Hit> {
    cast_filtered::<()>(world, ray, &[], None)
}

fn cast_filtered<F: bevy::ecs::query::QueryFilter>(
    world: &mut World,
    ray: Ray3d,
    candidates: &[Entity],
    mut all: Option<&mut Vec<Hit>>,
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
    let small_faces = world.get_resource::<SmallFaces>();
    // Reuse the reciprocal direction across candidates. Only invert the
    // model transform for meshes that pass the world-space broad phase.
    let mut broad = RayCast3d::from_ray(ray, f32::INFINITY);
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
        if let Some(bounds) = bounds
            && broad
                .aabb_intersection_at(&world_bounds(&transform, bounds))
                .is_none()
        {
            continue;
        }
        if transform.matrix3.determinant() == 0.0 {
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
        let small = small_faces.and_then(|cache| cache.0.get(&handle.id()));
        let Some(surface) = nearest(mesh, ray, &transform, small.map_or(&[], Vec::as_slice))
            .filter(|h| h.distance < broad.max)
        else {
            continue;
        };
        let Some((id, node_name)) = owner(world, entity) else {
            continue;
        };
        // World-space triangle edges also handle mirrored and non-uniform scales.
        let normal = surface
            .triangle
            .map(|[a, b, c]| (b - a).cross(c - a).normalize_or_zero())
            .unwrap_or_else(|| surface.normal.normalize_or_zero());
        let hit = Hit {
            id,
            node_name,
            instance_index: world
                .get::<crate::instances::InstanceIndex>(entity)
                .map(|i| i.0),
            position: ray.get_point(surface.distance).to_array(),
            distance: surface.distance,
            normal: normal.to_array(),
            uv: surface.uv.map(|v| v.to_array()),
        };
        if let Some(hits) = &mut all {
            hits.push(hit);
        } else {
            broad.max = hit.distance;
            result = Some(hit);
        }
    }
    result
}

fn nearest(
    mesh: &Mesh,
    ray: Ray3d,
    transform: &Affine3A,
    small: &[[Vec3; 3]],
) -> Option<RayMeshHit> {
    let points = mesh
        .try_attribute(Mesh::ATTRIBUTE_POSITION)
        .ok()?
        .as_float3()?;
    let passes = match mesh.primitive_topology() {
        PrimitiveTopology::TriangleList => 1,
        // Every third strip triangle forms a list. Both faces are pickable, so
        // alternating winding needs no conversion or temporary index buffer.
        PrimitiveTopology::TriangleStrip => 3,
        _ => return None,
    };
    let uvs = mesh
        .try_attribute(Mesh::ATTRIBUTE_UV_0)
        .ok()
        .and_then(|v| match v {
            bevy::mesh::VertexAttributeValues::Float32x2(data) => Some(data.as_slice()),
            _ => None,
        })
        .filter(|v| v.len() == points.len());
    let mut best = match mesh.try_indices_option().ok()? {
        Some(Indices::U16(v)) => cast_lists(ray, transform, points, Some(v), passes, uvs),
        Some(Indices::U32(v)) => cast_lists(ray, transform, points, Some(v), passes, uvs),
        None => cast_lists::<u32>(ray, transform, points, None, passes, uvs),
    };
    for &[a, b, c] in small {
        let u = b - a;
        let v = c - a;
        // Rebase at the first vertex and express the edges in local units.
        // The inverse scale in the transform keeps the hit in world units.
        let unit = u.length().max(v.length());
        let points = [[0.; 3], (u / unit).to_array(), (v / unit).to_array()];
        let pose = *transform
            * Affine3A::from_scale_rotation_translation(Vec3::splat(unit), Quat::IDENTITY, a);
        if let Some(hit) =
            ray_mesh_intersection::<u32>(ray, &pose, &points, None, None, None, Backfaces::Include)
            && best.as_ref().is_none_or(|b| hit.distance < b.distance)
        {
            best = Some(hit);
        }
    }
    best
}

fn cast_lists<I: Copy + TryInto<usize>>(
    ray: Ray3d,
    transform: &Affine3A,
    points: &[[f32; 3]],
    indices: Option<&[I]>,
    passes: usize,
    uvs: Option<&[[f32; 2]]>,
) -> Option<RayMeshHit> {
    fn triples<T>(data: &[T], start: usize) -> Option<&[T]> {
        let tail = data.get(start..)?;
        (tail.len() >= 3).then_some(tail.as_chunks::<3>().0.as_flattened())
    }

    (0..passes)
        .filter_map(|start| {
            let (vertices, list) = match indices {
                Some(v) => (points, Some(triples(v, start)?)),
                None => (triples(points, start)?, None),
            };
            ray_mesh_intersection(
                ray,
                transform,
                vertices,
                None,
                list,
                if indices.is_some() {
                    uvs
                } else {
                    uvs.and_then(|v| v.get(start..))
                },
                Backfaces::Include,
            )
            .map(|mut hit| {
                if passes == 3
                    && (start + 3 * hit.triangle_index.unwrap_or(0)) % 2 == 1
                    && let Some(triangle) = &mut hit.triangle
                {
                    triangle.swap(0, 1);
                }
                hit
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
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
    fn off_center_bounds_keep_mirrored_rotated_mesh_pickable() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[2.0_f32, -1., 0.], [4., -1., 0.], [3., 1., 0.]],
        );
        let handle = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let pose = Transform::from_xyz(2., 4., 1.)
            .with_scale(Vec3::new(-2., 0.5, 1.))
            .with_rotation(Quat::from_rotation_z(0.7));
        let eye = pose.transform_point(Vec3::new(3.6, -0.6, 5.));
        world.spawn((
            Mesh3d(handle),
            GlobalTransform::from(pose),
            Aabb::from_min_max(Vec3::new(2., -1., 0.), Vec3::new(4., 1., 0.)),
            Target(5),
            InheritedVisibility::VISIBLE,
        ));
        let hit = cast(&mut world, Ray3d::new(eye, Dir3::NEG_Z)).unwrap();
        assert!((hit.distance - 5.).abs() < 0.0001);
    }

    #[test]
    fn sphere_corners_do_not_intercept_background() {
        let sphere = Mesh::from(Sphere::new(1.));
        let cast = |eye| {
            nearest(
                &sphere,
                Ray3d::new(eye, Dir3::NEG_Z),
                &Affine3A::IDENTITY,
                &[],
            )
        };
        assert!(cast(Vec3::new(0.9, 0.9, 3.)).is_none());
        assert!(cast(Vec3::Z * 3.).is_some());
    }

    #[test]
    fn tiny_faces_still_occlude_larger_faces_in_the_same_mesh() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [-1.0_f32, -1., 0.],
                [1., -1., 0.],
                [0., 1., 0.],
                [-0.0001, -0.0001, 1.],
                [0.0001, -0.0001, 1.],
                [0., 0.0001, 1.],
            ],
        );
        let ray = Ray3d::new(Vec3::Z * 3., Dir3::NEG_Z);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_resource::<SmallFaces>()
            .add_systems(Last, track_small_faces);
        let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
        app.world_mut().spawn((
            Mesh3d(handle.clone()),
            GlobalTransform::IDENTITY,
            Target(1),
            InheritedVisibility::VISIBLE,
        ));
        app.update();
        let distance = cast(app.world_mut(), ray).unwrap().distance;
        assert!((distance - 2.).abs() < 0.0001, "{distance}");
        app.world_mut()
            .resource_mut::<Assets<Mesh>>()
            .get_mut(&handle)
            .unwrap()
            .insert_indices(Indices::U16(vec![0, 1, 2]));
        app.update();
        assert_eq!(cast(app.world_mut(), ray).unwrap().distance, 3.);
        assert!(app.world().resource::<SmallFaces>().0.is_empty());
    }

    #[test]
    fn picks_all_strip_offsets_from_both_sides_with_or_without_indices() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleStrip, default());
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [0.0_f32, 0., 0.],
                [0., 1., 0.],
                [1., 0., 0.],
                [1., 1., 0.],
                [2., 0., 0.],
            ],
        );
        for indices in [
            None,
            Some(Indices::U16(vec![0, 1, 2, 3, 4])),
            Some(Indices::U32(vec![0, 1, 2, 3, 4])),
        ] {
            if let Some(indices) = indices {
                mesh.insert_indices(indices);
            }
            for (x, y) in [(0.2, 0.2), (0.8, 0.8), (1.2, 0.2)] {
                for dir in [Dir3::Z, Dir3::NEG_Z] {
                    let ray = Ray3d::new(Vec3::new(x, y, -dir.z), dir);
                    assert_eq!(
                        nearest(&mesh, ray, &Affine3A::IDENTITY, &[])
                            .unwrap()
                            .distance,
                        1.
                    );
                }
            }
        }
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
    fn public_rays_sort_instance_hits_and_normalize_direction() {
        let (mut world, graph) = field(3);
        let mut request = RayRequest {
            seq: 1,
            all: true,
            ray: RaySource::World {
                origin: [4., 0., 0.],
                direction: [-2., 0., 0.],
            },
        };
        let hits = graph.raycast(&mut world, &request, 1.);
        assert_eq!(
            hits.iter().map(|h| h.instance_index).collect::<Vec<_>>(),
            [Some(2), Some(1), Some(0)]
        );
        assert!((hits[0].distance - 1.6).abs() < 0.001);
        assert_eq!(hits[0].normal, Vec3::X.to_array());
        assert!(hits[0].uv.is_some());
        request.all = false;
        let nearest = graph.raycast(&mut world, &request, 2.);
        assert_eq!(nearest.len(), 1);
        assert_eq!(nearest[0].instance_index, Some(2));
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

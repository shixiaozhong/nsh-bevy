//! CPU-owned triangle buffers for declarative meshes and pickable polylines.
use crate::{graph::Local, material::Paint, picking::Target};
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Input {
    Mesh {
        positions: Vec<[f32; 3]>,
        indices: Option<Vec<u32>>,
        normals: Option<Vec<[f32; 3]>>,
        uvs: Option<Vec<[f32; 2]>>,
    },
    Text {
        text: String,
        height: f32,
        depth: f32,
    },
    Line {
        points: Vec<[f32; 3]>,
        width: f32,
        closed: bool,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    pub id: u32,
    pub local: Local,
    pub material: Paint,
    pub surface: Option<crate::extensions::Call>,
    #[serde(default, deserialize_with = "decode")]
    data: Option<Arc<Buffer>>,
}

#[derive(Debug)]
pub(crate) struct Buffer {
    pub mesh: Mesh,
    pub positions: usize,
    pub vertices: usize,
}

pub(crate) fn decode<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> Result<Option<Arc<Buffer>>, D::Error> {
    Input::deserialize(de)?
        .build()
        .map(|data| Some(Arc::new(data)))
        .map_err(serde::de::Error::custom)
}

fn check_points(points: &[[f32; 3]]) -> Result<(), String> {
    if points
        .iter()
        .flatten()
        .any(|v| !v.is_finite() || v.abs() > 10000.)
    {
        return Err("Vertex coordinates out of range".into());
    }
    Ok(())
}

impl Input {
    fn build(self) -> Result<Buffer, String> {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        let count = match self {
            Self::Mesh {
                positions,
                indices,
                normals,
                uvs,
            } => {
                let n = positions.len();
                if !(3..=100_000).contains(&n) {
                    return Err("Mesh vertex count must be between 3 and 100000".into());
                }
                check_points(&positions)?;
                let indices = indices.unwrap_or_else(|| (0..n as u32).collect());
                if indices.is_empty()
                    || !indices.len().is_multiple_of(3)
                    || indices.len() > 300_000
                    || indices.iter().any(|&i| i as usize >= n)
                {
                    return Err("Invalid Mesh triangle index count or range".into());
                }
                for tri in indices.as_chunks::<3>().0 {
                    let [a, b, c] = tri.map(|i| Vec3::from(positions[i as usize]));
                    if (b - a).cross(c - a).try_normalize().is_none() {
                        return Err("Mesh contains degenerate triangles".into());
                    }
                }
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
                mesh.insert_indices(Indices::U32(indices));
                if let Some(normals) = normals {
                    if normals.len() != n {
                        return Err("Mesh normal count does not match vertex count".into());
                    }
                    let normals = normals
                        .into_iter()
                        .map(|v| {
                            Vec3::from(v)
                                .try_normalize()
                                .map(|v| v.to_array())
                                .ok_or("Invalid Mesh normal")
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
                } else {
                    mesh.compute_smooth_normals();
                }
                if let Some(uvs) = uvs {
                    if uvs.len() != n
                        || uvs
                            .iter()
                            .flatten()
                            .any(|x| !x.is_finite() || x.abs() > 10000.)
                    {
                        return Err("Invalid Mesh UV count or range".into());
                    }
                    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
                    mesh.generate_tangents()
                        .map_err(|e| format!("Failed to generate Mesh tangents: {e}"))?;
                }
                n
            }
            Self::Text {
                text,
                height,
                depth,
            } => {
                #[cfg(not(feature = "text3d"))]
                {
                    let _ = (text, height, depth);
                    return Err(
                        "The text3d feature is disabled; enable nsh-bevy's text3d feature in Cargo.toml or use Label3D"
                            .into(),
                    );
                }
                #[cfg(feature = "text3d")]
                {
                    if text.trim().is_empty()
                        || text.chars().count() > 64
                        || !(0.001..=100.).contains(&height)
                        || !(0.001..=100.).contains(&depth)
                    {
                        return Err(
                            "Text3D requires 1 to 64 characters, with height and depth between 0.001 and 100".into(),
                        );
                    }
                    use meshtext::{MeshGenerator, MeshText, TextSection};
                    let mut generator = MeshGenerator::new(bevy::text::DEFAULT_FONT_DATA);
                    for ch in text.chars() {
                        if ch.is_control() || generator.font().glyph_index(ch).is_none() {
                            return Err(format!(
                                "Built-in Text3D font does not contain glyph {ch:?}; use Label3D for multilingual labels"
                            ));
                        }
                    }
                    let section: MeshText = generator
                        .generate_section(&text, false, None)
                        .map_err(|e| format!("Failed to generate Text3D mesh: {e}"))?;
                    if section.vertices.len() > 300_000 || section.vertices.is_empty() {
                        return Err("Text3D mesh supports at most 100000 vertices".into());
                    }
                    let min = Vec3::from(section.bbox.min.to_array());
                    let max = Vec3::from(section.bbox.max.to_array());
                    let span = max - min;
                    if span.y <= 0. || span.z <= 0. {
                        return Err("Invalid Text3D glyph geometry".into());
                    }
                    let scale = Vec3::new(height / span.y, height / span.y, depth / span.z);
                    let points: Vec<[f32; 3]> = section
                        .vertices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|p| ((Vec3::from_slice(p) - (min + max) * 0.5) * scale).to_array())
                        .collect();
                    check_points(&points)?;
                    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
                    mesh.compute_flat_normals();
                    0
                }
            }
            Self::Line {
                points,
                width,
                closed,
            } => {
                let n = points.len();
                if n < if closed { 3 } else { 2 } || n > 8192 || !(0.0001..=1000.).contains(&width)
                {
                    return Err("Line point count or width out of range".into());
                }
                check_points(&points)?;
                tube(&mut mesh, points, width * 0.5, closed)?;
                n
            }
        };
        Ok(Buffer {
            vertices: mesh.count_vertices(),
            positions: count,
            mesh,
        })
    }
}

// Sweep an octagonal cross-section in local space. Parallel transport keeps
// consecutive rings aligned for vertical segments and non-planar paths.
fn tube(mesh: &mut Mesh, input: Vec<[f32; 3]>, radius: f32, closed: bool) -> Result<(), String> {
    const SIDES: usize = 8;
    let points: Vec<_> = input.into_iter().map(Vec3::from).collect();
    let n = points.len();
    let segments = n - usize::from(!closed);
    let dirs = (0..segments)
        .map(|i| {
            (points[(i + 1) % n] - points[i])
                .try_normalize()
                .ok_or("Adjacent Line points cannot coincide")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut previous = dirs[0];
    let mut axis = previous.any_orthonormal_vector();
    for (i, &point) in points.iter().enumerate() {
        let tangent = if !closed && i == 0 {
            dirs[0]
        } else if !closed && i == n - 1 {
            dirs[n - 2]
        } else {
            (dirs[(i + n - 1) % n] + dirs[i])
                .try_normalize()
                .ok_or("Line cannot fold back on itself")?
        };
        axis = Quat::from_rotation_arc(previous, tangent) * axis;
        let side = tangent.cross(axis).normalize();
        axis = side.cross(tangent);
        previous = tangent;
        for j in 0..SIDES {
            let (s, c) = (std::f32::consts::TAU * j as f32 / SIDES as f32).sin_cos();
            let normal = axis * c + side * s;
            vertices.push((point + normal * radius).to_array());
            normals.push(normal.to_array());
        }
    }
    for i in 0..segments {
        let next = (i + 1) % n;
        // Close a twisted loop using the closest pair of ring vertices.
        let offset = if next == 0 {
            let last = Vec3::from(normals[i * SIDES]);
            (0..SIDES)
                .max_by(|&a, &b| {
                    last.dot(normals[a].into())
                        .total_cmp(&last.dot(normals[b].into()))
                })
                .unwrap()
        } else {
            0
        };
        for j in 0..SIDES {
            let a = (i * SIDES + j) as u32;
            let b = (i * SIDES + (j + 1) % SIDES) as u32;
            let c = (next * SIDES + (j + offset) % SIDES) as u32;
            let d = (next * SIDES + (j + offset + 1) % SIDES) as u32;
            indices.extend([a, b, c, b, d, c]);
        }
    }
    if !closed {
        let end = ((n - 1) * SIDES) as u32;
        for i in 1..SIDES as u32 - 1 {
            indices.extend([0, i + 1, i, end, end + i, end + i + 1]);
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    Ok(())
}

impl Geometry {
    pub fn inherit(&mut self, old: &Self) {
        self.data = old.data.clone();
    }
    pub fn positions(&self) -> usize {
        self.data.as_ref().map_or(0, |d| d.positions)
    }
    pub fn validate(&self) -> Result<usize, String> {
        let data = self.data.as_ref().ok_or("Missing geometry data")?;
        self.material.validate()?;
        if (self.material.textured()
            || self
                .surface
                .as_ref()
                .is_some_and(crate::extensions::Call::is_screen))
            && !data.mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0)
        {
            return Err("Mesh UVs are required when using textures".into());
        }
        Ok(data.vertices)
    }
}

pub struct Draw {
    pub(crate) entity: Entity,
    data: Arc<Buffer>,
    paint: Paint,
    material: Handle<StandardMaterial>,
    mesh: Handle<Mesh>,
}

impl Draw {
    pub fn sync(world: &mut World, old: Option<Self>, parent: Entity, spec: Geometry) -> Self {
        let data = spec.data.expect("validated geometry");
        let transform = spec.local.transform(Vec3::ONE);
        if let Some(mut old) = old {
            if !Arc::ptr_eq(&data, &old.data) {
                *world
                    .resource_mut::<Assets<Mesh>>()
                    .get_mut(&old.mesh)
                    .expect("owned mesh") = data.mesh.clone();
                world
                    .entity_mut(old.entity)
                    .remove::<Aabb>()
                    .insert(Mesh3d(old.mesh.clone()));
                old.data = data;
            }
            if old.paint != spec.material {
                *world
                    .resource_mut::<Assets<StandardMaterial>>()
                    .get_mut(&old.material)
                    .expect("owned paint") = spec.material.build();
                old.paint = spec.material;
            }
            crate::tween::sync(world, old.entity, parent, transform, spec.local.transition);
            return old;
        }
        let mesh = world.resource_mut::<Assets<Mesh>>().add(data.mesh.clone());
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(spec.material.build());
        let entity = world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Target(spec.id),
                ChildOf(parent),
                transform,
            ))
            .id();
        Self {
            entity,
            data,
            paint: spec.material,
            material,
            mesh,
        }
    }
    pub fn remove_all(world: &mut World, items: BTreeMap<u32, Self>) {
        for old in items.into_values() {
            world.despawn(old.entity);
            world
                .resource_mut::<Assets<StandardMaterial>>()
                .remove(old.material.id());
            world.resource_mut::<Assets<Mesh>>().remove(old.mesh.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[cfg(feature = "text3d")]
    #[test]
    fn text_is_centered_extruded_and_rejects_missing_glyphs() {
        let build = |text: &str| {
            Input::Text {
                text: text.into(),
                height: 1.,
                depth: 0.2,
            }
            .build()
        };
        let mesh = build("NSH").unwrap().mesh;
        use bevy::camera::primitives::MeshAabb;
        let bounds = mesh.get_aabb().unwrap();
        assert!(bounds.center.length() < 0.0001);
        assert!((bounds.half_extents.y - 0.5).abs() < 0.0001);
        assert!((bounds.half_extents.z - 0.1).abs() < 0.0001);
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        for text in ["  ", "\u{2603}", "a\nb", &"a".repeat(65)] {
            assert!(build(text).is_err());
        }
    }

    #[cfg(not(feature = "text3d"))]
    #[test]
    fn text_is_rejected_when_feature_disabled() {
        let err = Input::Text {
            text: "NSH".into(),
            height: 1.,
            depth: 0.2,
        }
        .build()
        .unwrap_err();
        assert!(err.contains("text3d"));
    }

    #[test]
    fn builds_normals_and_tangents_and_rejects_malformed_triangles() {
        let mut raw =
            json!({"kind":"mesh","positions":[[0,0,0],[1,0,0],[0,1,0]],"uvs":[[0,0],[1,0],[0,1]]});
        let build = |v: &serde_json::Value| Input::deserialize(v).unwrap().build();
        let m = build(&raw).unwrap().mesh;
        assert!(m.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        assert!(m.contains_attribute(Mesh::ATTRIBUTE_TANGENT));
        assert_eq!(m.triangles().unwrap().count(), 1);
        for (key, value) in [
            ("indices", json!([0, 1, 3])),
            ("indices", json!([0, 1, 1])),
            ("indices", json!([0, 1])),
            ("normals", json!([[0, 0, 0], [0, 0, 1], [0, 0, 1]])),
            ("uvs", json!([[0, 0]])),
            ("positions", json!([[0, 0, 0], [1, 0, 0], [2, 0, 0]])),
        ] {
            let old = raw[key].take();
            raw[key] = value;
            assert!(build(&raw).is_err(), "{key}");
            raw[key] = old;
        }
    }

    #[test]
    fn paths_use_triangle_geometry_and_handle_vertical_segments() {
        let make = |points: Vec<[f32; 3]>, closed| {
            Input::Line {
                points,
                width: 0.1,
                closed,
            }
            .build()
        };
        let p = vec![[0., 0., 0.], [0., 1., 0.], [1., 1., 0.]];
        let line = make(p.clone(), false).unwrap();
        assert_eq!(line.mesh.triangles().unwrap().count(), 44);
        let looped = make(p, true).unwrap();
        assert_eq!(looped.mesh.triangles().unwrap().count(), 48);
        assert!(make(vec![[0.; 3]; 2], false).is_err());
        assert!(make(vec![[0.; 3], [1.; 3]], true).is_err());
    }
}

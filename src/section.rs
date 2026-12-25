//! Instance-local cuts on static triangle meshes, shared by rendering and picking.
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    mesh::{PrimitiveTopology, VertexAttributeValues as Values},
    prelude::*,
};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plane {
    normal: [f32; 3],
    offset: f32,
}
impl Plane {
    pub fn equation(&self) -> Result<Vec4, String> {
        let n = Vec3::from(self.normal)
            .try_normalize()
            .ok_or("Invalid clipping plane normal")?;
        if !self.offset.is_finite() || self.offset.abs() > 10000. {
            return Err("Invalid clipping plane offset".into());
        }
        Ok(n.extend(-self.offset))
    }
}

#[derive(Default)]
pub struct Cut {
    // Keep the shared source alive while an instance uses a private slice.
    source: Option<(Handle<Mesh>, Vec4)>,
}

impl Cut {
    pub fn apply(
        &mut self,
        world: &mut World,
        entity: Entity,
        plane: Option<Vec4>,
    ) -> Result<(), String> {
        let Some(plane) = plane else {
            if let Some((original, _)) = self.source.take() {
                world
                    .entity_mut(entity)
                    .remove::<Aabb>()
                    .insert((Mesh3d(original), Visibility::Inherited));
            }
            return Ok(());
        };
        let transform = world.get::<Transform>(entity).copied().unwrap_or_default();
        let plane = transform.to_matrix().transpose() * plane;
        let original = if let Some((source, old)) = &self.source {
            if *old == plane {
                return Ok(());
            }
            source.clone()
        } else {
            world
                .get::<Mesh3d>(entity)
                .ok_or("Missing mesh to clip")?
                .0
                .clone()
        };
        let mut assets = world.resource_mut::<Assets<Mesh>>();
        let cut = slice(
            assets
                .get(&original)
                .ok_or("Source mesh for clipping is not ready")?,
            plane,
        )?;
        let (handle, visibility) = match cut {
            Some(mesh) => (assets.add(mesh), Visibility::Inherited),
            None => (original.clone(), Visibility::Hidden),
        };
        self.source = Some((original, plane));
        world
            .entity_mut(entity)
            .remove::<Aabb>()
            .insert((Mesh3d(handle), visibility));
        Ok(())
    }
}

// Original vertex or an intersection along an original edge.
#[derive(Clone, Copy)]
struct Sample(usize, usize, f32);
fn interpolate<const N: usize>(values: &[[f32; N]], samples: &[Sample]) -> Vec<[f32; N]> {
    samples
        .iter()
        .map(|&Sample(a, b, t)| std::array::from_fn(|i| values[a][i] * (1. - t) + values[b][i] * t))
        .collect()
}

fn slice(mesh: &Mesh, plane: Vec4) -> Result<Option<Mesh>, String> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList
        || mesh.has_morph_targets()
        || mesh.contains_attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
    {
        return Err("Clipping only supports static triangle meshes".into());
    }
    let Some(Values::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return Err("Clipping requires 3D vertex positions".into());
    };
    let indices: Vec<usize> = mesh
        .indices()
        .map(|i| i.iter().collect())
        .unwrap_or_else(|| (0..points.len()).collect());
    if indices.len() > 3_000_000
        || !indices.len().is_multiple_of(3)
        || indices.iter().any(|&i| i >= points.len())
    {
        return Err("Clipping index out of bounds or invalid".into());
    }
    let mut samples = Vec::new();
    let distance = |i: usize| plane.dot(Vec3::from(points[i]).extend(1.));
    for tri in indices.as_chunks::<3>().0 {
        let mut polygon = [Sample(0, 0, 0.); 4];
        let mut n = 0;
        for j in 0..3 {
            let (a, b) = (tri[j], tri[(j + 1) % 3]);
            let (da, db) = (distance(a), distance(b));
            if da <= 0. {
                polygon[n] = Sample(a, a, 0.);
                n += 1;
            }
            if (da < 0. && db > 0.) || (da > 0. && db < 0.) {
                polygon[n] = Sample(a, b, da / (da - db));
                n += 1;
            }
        }
        for k in 2..n {
            samples.extend([polygon[0], polygon[k - 1], polygon[k]]);
        }
    }
    if samples.is_empty() {
        return Ok(None);
    }
    let mut result = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    for (attr, values) in mesh.attributes() {
        if values.len() != points.len() {
            return Err("Mesh attribute lengths do not match".into());
        }
        let out = match values {
            Values::Float32x2(a) => Values::Float32x2(interpolate(a, &samples)),
            Values::Float32x3(a) => Values::Float32x3(interpolate(a, &samples)),
            Values::Float32x4(a) => Values::Float32x4(interpolate(a, &samples)),
            _ => return Err(format!("Unsupported clipping attribute {}", attr.name)),
        };
        result.insert_attribute(*attr, out);
    }
    result.insert_indices(bevy::mesh::Indices::U32(
        (0..samples.len() as u32).collect(),
    ));
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clips_crossings_preserves_uvs_and_restores_original() {
        let mut w = World::new();
        w.init_resource::<Assets<Mesh>>();
        let source = w
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(Cuboid::from_length(2.)));
        let entity = w.spawn(Mesh3d(source.clone())).id();
        let mut cut = Cut::default();
        cut.apply(&mut w, entity, Some(Vec4::X)).unwrap();
        let h = &w.get::<Mesh3d>(entity).unwrap().0;
        assert_ne!(h, &source);
        let result = w.resource::<Assets<Mesh>>().get(h).unwrap();
        assert!(result.contains_attribute(Mesh::ATTRIBUTE_UV_0));
        assert!(
            result
                .triangles()
                .unwrap()
                .all(|t| t.vertices.iter().all(|p| p.x <= 0.))
        );
        cut.apply(&mut w, entity, Some(Vec4::X + Vec4::W * 3.))
            .unwrap();
        assert_eq!(*w.get::<Visibility>(entity).unwrap(), Visibility::Hidden);
        cut.apply(&mut w, entity, None).unwrap();
        assert_eq!(w.get::<Mesh3d>(entity).unwrap().0, source);
        assert_eq!(*w.get::<Visibility>(entity).unwrap(), Visibility::Inherited);
    }
}

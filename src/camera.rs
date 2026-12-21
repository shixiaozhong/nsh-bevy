//! Frame the visible bounds after Bevy propagates hierarchy transforms.
use crate::picking::Target;
use bevy::{camera::primitives::Aabb, prelude::*};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Focus {
    id: Option<u32>,
    node: Option<String>,
}

#[derive(Clone, Copy)]
pub struct Framing {
    pub center: Vec3,
    pub distance: f32,
}

impl Focus {
    fn includes(&self, world: &World, mut entity: Entity) -> bool {
        let mut matched = self.node.is_none();
        loop {
            if let Some(target) = world.get::<Target>(entity)
                && self.id.is_none_or(|id| target.0 == id)
            {
                return matched;
            }
            let Some(parent) = world.get::<ChildOf>(entity) else {
                return false;
            };
            entity = parent.parent();
            matched |= world
                .get::<Name>(entity)
                .is_some_and(|name| Some(name.as_str()) == self.node.as_deref());
        }
    }

    pub fn resolve(&self, world: &mut World, camera: Entity) -> Result<Framing, String> {
        let mut query = world.query_filtered::<(
            Entity,
            &GlobalTransform,
            &Aabb,
            &InheritedVisibility,
            Option<&MeshMaterial3d<StandardMaterial>>,
        ), With<Mesh3d>>();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for (e, t, b, visible, material) in query.iter(world) {
            if !visible.get() || !self.includes(world, e) {
                continue;
            }
            if material
                .and_then(|m| world.resource::<Assets<StandardMaterial>>().get(&m.0))
                .is_some_and(|m| m.base_color.alpha() == 0.)
            {
                continue;
            }
            let a = t.affine();
            let center = a.transform_point3a(b.center);
            let extent = a.matrix3.x_axis.abs() * b.half_extents.x
                + a.matrix3.y_axis.abs() * b.half_extents.y
                + a.matrix3.z_axis.abs() * b.half_extents.z;
            lo = lo.min((center - extent).into());
            hi = hi.max((center + extent).into());
        }
        let Some(Projection::Perspective(p)) = world.get::<Projection>(camera) else {
            return Err("需要透视相机".into());
        };
        Framing::from_bounds(lo, hi, p.fov, p.aspect_ratio)
    }
}

impl Framing {
    fn from_bounds(lo: Vec3, hi: Vec3, fov: f32, aspect: f32) -> Result<Self, String> {
        if !lo.is_finite() || !hi.is_finite() || aspect <= 0. {
            return Err("没有可聚焦的可见对象".into());
        }
        let half = ((fov * 0.5).tan() * aspect.min(1.)).atan();
        let distance = (hi - lo).length() * 0.55 / half.sin();
        Ok(Self {
            center: (lo + hi) * 0.5,
            distance: distance.max(0.2),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_accounts_for_narrow_viewports_and_empty_scenes() {
        let fit = |w| Framing::from_bounds(Vec3::ZERO, Vec3::ONE, 0.8, w).unwrap();
        assert!(fit(0.5).distance > fit(2.).distance);
        assert_eq!(fit(1.).center, Vec3::splat(0.5));
        assert!(Framing::from_bounds(Vec3::splat(f32::INFINITY), Vec3::ZERO, 0.8, 1.).is_err());
    }
}

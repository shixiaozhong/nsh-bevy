//! Frame the visible bounds after Bevy propagates hierarchy transforms.
use crate::picking::{Target, world_bounds};
use bevy::{
    camera::{ScalingMode, primitives::Aabb},
    prelude::*,
};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Lens {
    #[serde(default)]
    pub orthographic: bool,
    fov: Option<f32>,
    height: Option<f32>,
    near: Option<f32>,
    far: Option<f32>,
    pub transition: Option<crate::tween::Transition>,
}

impl Lens {
    pub fn validate(self) -> Result<(), String> {
        let near = self
            .near
            .unwrap_or(if self.orthographic { 0. } else { 0.1 });
        let far = self.far.unwrap_or(1000.);
        if !(near.is_finite() && far.is_finite() && near < far)
            || near < 0.
            || (!self.orthographic && near == 0.)
            || self
                .fov
                .is_some_and(|v| !(0.001..std::f32::consts::PI).contains(&v))
            || self
                .height
                .is_some_and(|v| !(0.001..=100_000.).contains(&v))
            || self
                .transition
                .is_some_and(|t| !(1..=60_000).contains(&t.duration_ms))
        {
            return Err(
                "Invalid camera FOV, orthographic height, clipping planes, or transition duration"
                    .into(),
            );
        }
        Ok(())
    }

    pub fn projection(self, framing: Option<Framing>, zoom: f32) -> Projection {
        if self.orthographic {
            let mut p = OrthographicProjection::default_3d();
            p.near = self.near.unwrap_or(p.near);
            p.far = self.far.unwrap_or(p.far);
            p.scaling_mode = ScalingMode::FixedVertical {
                viewport_height: framing.map_or(self.height.unwrap_or(6.), |f| f.height),
            };
            p.scale = zoom;
            Projection::Orthographic(p)
        } else {
            let mut p = PerspectiveProjection::default();
            p.fov = self.fov.unwrap_or(p.fov);
            p.near = self.near.unwrap_or(p.near);
            p.far = self.far.unwrap_or(p.far);
            Projection::Perspective(p)
        }
    }
}

#[derive(Deserialize)]
pub struct Focus {
    id: Option<u32>,
    node: Option<String>,
}

#[derive(Clone, Copy)]
pub struct Framing {
    pub center: Vec3,
    pub distance: f32,
    pub height: f32,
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
            let bounds = world_bounds(&t.affine(), b);
            lo = lo.min(bounds.min.into());
            hi = hi.max(bounds.max.into());
        }
        match world.get::<Projection>(camera) {
            Some(Projection::Perspective(p)) => Framing::from_bounds(lo, hi, p.fov, p.aspect_ratio),
            Some(Projection::Orthographic(p)) => Framing::from_bounds(
                lo,
                hi,
                PerspectiveProjection::default().fov,
                p.area.width() / p.area.height(),
            ),
            _ => Err("Camera projection is unavailable".into()),
        }
    }
}

impl Framing {
    fn from_bounds(lo: Vec3, hi: Vec3, fov: f32, aspect: f32) -> Result<Self, String> {
        if !lo.is_finite() || !hi.is_finite() || !aspect.is_finite() || aspect <= 0. {
            return Err("No visible objects to focus".into());
        }
        let half = ((fov * 0.5).tan() * aspect.min(1.)).atan();
        let distance = (hi - lo).length() * 0.55 / half.sin();
        Ok(Self {
            center: (lo + hi) * 0.5,
            distance: distance.max(0.2),
            height: ((hi - lo).length() * 1.1 / aspect.min(1.)).max(0.001),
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
        assert_eq!(fit(0.5).height, 2. * fit(2.).height);
        assert_eq!(fit(1.).center, Vec3::splat(0.5));
        assert!(Framing::from_bounds(Vec3::splat(f32::INFINITY), Vec3::ZERO, 0.8, 1.).is_err());
    }

    #[test]
    fn projection_validates_ranges_and_zoom_changes_orthographic_span() {
        let p = Lens {
            orthographic: true,
            height: Some(8.),
            near: Some(0.),
            far: Some(30.),
            ..default()
        };
        assert!(p.validate().is_ok());
        let mut projection = p.projection(None, 0.5);
        projection.update(800., 400.);
        let Projection::Orthographic(o) = projection else {
            panic!("expected orthographic projection")
        };
        assert_eq!(o.area.size(), Vec2::new(8., 4.));
        assert_eq!(o.far, 30.);
        assert!(
            Lens {
                orthographic: false,
                ..p
            }
            .validate()
            .is_err()
        );
        assert!(Lens { far: Some(0.), ..p }.validate().is_err());
        assert!(
            Lens {
                fov: Some(std::f32::consts::PI),
                ..default()
            }
            .validate()
            .is_err()
        );
        assert!(
            Lens {
                height: Some(0.),
                ..p
            }
            .validate()
            .is_err()
        );
    }
}

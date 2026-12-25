//! Paint for TSX primitives and optional per-instance glTF material overrides.
use crate::texture::{self, Cache, Usage};
use bevy::{math::Affine2, prelude::*};
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Paint {
    pub color: String,
    pub metalness: f32,
    pub roughness: f32,
    pub opacity: f32,
    pub emissive: Option<String>,
    reflectance: Option<f32>,
    clearcoat: Option<f32>,
    clearcoat_roughness: Option<f32>,
    emissive_intensity: Option<f32>,
    alpha_cutoff: Option<f32>,
    double_sided: Option<bool>,
    unlit: Option<bool>,
    map: Option<String>,
    normal_map: Option<String>,
    metallic_roughness_map: Option<String>,
    emissive_map: Option<String>,
    repeat: Option<[f32; 2]>,
    offset: Option<[f32; 2]>,
    #[serde(skip)]
    images: [Option<Handle<Image>>; 4],
}

pub(crate) fn rgb(hex: &str) -> Result<Srgba, String> {
    if hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Srgba::hex(hex).map_err(|_| "Color must use #RRGGBB format".into());
    }
    Err("Color must use #RRGGBB format".into())
}

impl Paint {
    pub fn textured(&self) -> bool {
        self.map.is_some()
            || self.normal_map.is_some()
            || self.metallic_roughness_map.is_some()
            || self.emissive_map.is_some()
    }
    pub fn bind(&mut self, cache: &mut Cache, world: &mut World) -> Result<(), String> {
        for (i, (path, usage)) in [
            (&self.map, Usage::Color),
            (&self.normal_map, Usage::Data),
            (&self.metallic_roughness_map, Usage::Data),
            (&self.emissive_map, Usage::Color),
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(path) = path {
                self.images[i] = cache.get(world, path, usage)?;
            }
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        rgb(&self.color)?;
        if let Some(hex) = &self.emissive {
            rgb(hex)?;
        }
        if ![self.metalness, self.roughness, self.opacity]
            .iter()
            .all(|v| (0.0..=1.0).contains(v))
        {
            return Err("Metalness, roughness, and opacity must be between 0 and 1".into());
        }
        for path in [
            &self.map,
            &self.normal_map,
            &self.metallic_roughness_map,
            &self.emissive_map,
        ]
        .into_iter()
        .flatten()
        {
            texture::validate(path, false)?;
        }
        if [
            self.reflectance,
            self.clearcoat,
            self.clearcoat_roughness,
            self.alpha_cutoff,
        ]
        .into_iter()
        .flatten()
        .any(|v| !(0.0..=1.0).contains(&v))
            || self
                .emissive_intensity
                .is_some_and(|v| !(0.0..=1000.).contains(&v))
            || self
                .repeat
                .is_some_and(|a| a.iter().any(|x| !(0.001..=1000.).contains(&x.abs())))
            || self
                .offset
                .is_some_and(|a| a.iter().any(|x| !x.is_finite() || x.abs() > 10000.))
        {
            return Err("Invalid material reflectance, clearcoat, alphaCutoff, emissiveStrength, or UV parameters".into());
        }
        Ok(())
    }

    pub fn build(&self) -> StandardMaterial {
        // Preserve the 0.2 palette on the NSH UNORM target for shorthand color.
        let c = rgb(&self.color).expect("validated color");
        let emissive = match &self.emissive {
            Some(hex) => {
                let e = rgb(hex).expect("validated emissive");
                LinearRgba::rgb(e.red, e.green, e.blue)
            }
            None => LinearRgba::rgb(c.red * 0.35, c.green * 0.35, c.blue * 0.35),
        };
        StandardMaterial {
            base_color: Color::linear_rgba(c.red, c.green, c.blue, self.opacity),
            metallic: self.metalness,
            perceptual_roughness: self.roughness,
            emissive: emissive * self.emissive_intensity.unwrap_or(1.),
            reflectance: self.reflectance.unwrap_or(0.5),
            clearcoat: self.clearcoat.unwrap_or(0.),
            clearcoat_perceptual_roughness: self.clearcoat_roughness.unwrap_or(0.5),
            double_sided: self.double_sided.unwrap_or(false),
            cull_mode: if self.double_sided == Some(true) {
                None
            } else {
                Some(bevy::render::render_resource::Face::Back)
            },
            unlit: self.unlit.unwrap_or(false),
            base_color_texture: self.images[0].clone(),
            normal_map_texture: self.images[1].clone(),
            metallic_roughness_texture: self.images[2].clone(),
            emissive_texture: self.images[3].clone(),
            uv_transform: Affine2::from_scale_angle_translation(
                self.repeat.unwrap_or([1., 1.]).into(),
                0.,
                self.offset.unwrap_or_default().into(),
            ),
            alpha_mode: if let Some(cutoff) = self.alpha_cutoff {
                AlphaMode::Mask(cutoff)
            } else if self.opacity < 1.0 {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            ..default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forwards_pbr_and_alpha_and_rejects_bad_input() {
        let mut p = Paint {
            color: "#128aff".into(),
            metalness: 0.8,
            roughness: 0.21,
            opacity: 0.4,
            emissive: Some("#ff0000".into()),
            ..default()
        };
        p.validate().unwrap();
        let m = p.build();
        assert_eq!(m.alpha_mode, AlphaMode::Blend);
        assert_eq!(
            (m.metallic, m.perceptual_roughness, m.base_color.alpha()),
            (0.8, 0.21, 0.4)
        );
        assert_eq!(m.emissive, LinearRgba::rgb(1., 0., 0.));
        p.opacity = 1.;
        assert_eq!(p.build().alpha_mode, AlphaMode::Opaque);
        p.metalness = -0.2;
        assert!(p.validate().is_err());
        p.metalness = 0.;
        p.emissive = Some("bad".into());
        assert!(p.validate().is_err());
    }

    #[test]
    fn validates_coating_mask_and_uv_transform() {
        let mut p = Paint {
            color: "#ffffff".into(),
            opacity: 1.,
            double_sided: Some(true),
            alpha_cutoff: Some(0.4),
            clearcoat: Some(0.8),
            repeat: Some([2., 3.]),
            offset: Some([0.5, 0.]),
            ..default()
        };
        p.validate().unwrap();
        let m = p.build();
        assert!(m.double_sided && m.cull_mode.is_none());
        assert_eq!(m.alpha_mode, AlphaMode::Mask(0.4));
        assert_eq!(m.clearcoat, 0.8);
        assert_eq!(
            m.uv_transform.transform_point2(Vec2::ONE),
            Vec2::new(2.5, 3.)
        );
        p.clearcoat = Some(3.);
        assert!(p.validate().is_err());
        p.clearcoat = None;
        p.repeat = Some([0., 1.]);
        assert!(p.validate().is_err());
    }
}

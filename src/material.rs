//! Paint for TSX primitives and optional per-instance glTF material overrides.
use bevy::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    pub color: String,
    pub metalness: f32,
    pub roughness: f32,
    pub opacity: f32,
    pub emissive: Option<String>,
}

pub(crate) fn rgb(hex: &str) -> Result<Srgba, String> {
    if hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Srgba::hex(hex).map_err(|_| "颜色格式应为 #RRGGBB".into());
    }
    Err("颜色格式应为 #RRGGBB".into())
}

impl Paint {
    pub fn validate(&self) -> Result<(), String> {
        rgb(&self.color)?;
        if let Some(hex) = &self.emissive {
            rgb(hex)?;
        }
        if ![self.metalness, self.roughness, self.opacity]
            .iter()
            .all(|v| (0.0..=1.0).contains(v))
        {
            return Err("金属度、粗糙度和不透明度必须在 0 到 1 之间".into());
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
            emissive,
            alpha_mode: if self.opacity < 1.0 {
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
}

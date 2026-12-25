//! Optional per-camera features. Keep existing canvases on the original LDR path.
use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::Hdr,
    core_pipeline::{
        prepass::{DepthPrepass, NormalPrepass},
        tonemapping::Tonemapping,
    },
    pbr::ScreenSpaceAmbientOcclusion,
    post_process::bloom::Bloom,
    prelude::*,
};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Tone {
    #[default]
    None,
    Reinhard,
    Aces,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Aa {
    Off,
    #[default]
    Msaa4,
    Fxaa,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Effects {
    tone_mapping: Tone,
    anti_alias: Aa,
    bloom: f32,
    ssao: bool,
}
impl Effects {
    pub fn validate(self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.bloom) {
            return Err("Bloom intensity must be between 0 and 1".into());
        }
        if self.ssao && self.anti_alias == Aa::Msaa4 {
            return Err("SSAO requires MSAA to be disabled or FXAA enabled".into());
        }
        Ok(())
    }
    pub fn supported(self, limit: u32) -> bool {
        !self.ssao || limit >= 5
    }
    pub fn apply(self, world: &mut World, camera: Entity) {
        let mut e = world.entity_mut(camera);
        e.remove::<(
            Bloom,
            Fxaa,
            ScreenSpaceAmbientOcclusion,
            DepthPrepass,
            NormalPrepass,
            Hdr,
        )>();
        let tone = match self.tone_mapping {
            Tone::None => Tonemapping::None,
            Tone::Reinhard => Tonemapping::Reinhard,
            Tone::Aces => Tonemapping::AcesFitted,
        };
        e.insert((
            tone,
            if self.anti_alias == Aa::Msaa4 {
                Msaa::Sample4
            } else {
                Msaa::Off
            },
        ));
        if self.tone_mapping != Tone::None || self.ssao || self.bloom > 0. {
            e.insert(Hdr);
        }
        if self.bloom > 0. {
            e.insert(Bloom {
                intensity: self.bloom,
                ..Bloom::NATURAL
            });
        }
        if self.ssao {
            e.insert(ScreenSpaceAmbientOcclusion::default());
        }
        if self.anti_alias == Aa::Fxaa {
            e.insert(Fxaa::default());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_multisampled_ssao_and_can_clear_hdr() {
        let mut w = World::new();
        let c = w.spawn(Camera3d::default()).id();
        assert!(
            Effects {
                ssao: true,
                ..default()
            }
            .validate()
            .is_err()
        );
        let fx = Effects {
            ssao: true,
            anti_alias: Aa::Fxaa,
            bloom: 0.5,
            ..default()
        };
        assert!(!fx.supported(4));
        fx.apply(&mut w, c);
        assert!(w.get::<DepthPrepass>(c).is_some());
        Effects::default().apply(&mut w, c);
        assert!(w.get::<Hdr>(c).is_none() && w.get::<DepthPrepass>(c).is_none());
        assert_eq!(w.get::<Msaa>(c), Some(&Msaa::Sample4));
    }
}

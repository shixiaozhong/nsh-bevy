//! Built-in examples of the same extension API that host plugins use.
use crate::extensions::{
    register_component, register_material, register_post_process, register_screen,
};
use bevy::{
    asset::uuid_handle,
    core_pipeline::fullscreen_material::FullscreenMaterial,
    prelude::*,
    reflect::TypePath,
    render::{
        RenderApp,
        extract_component::ExtractComponent,
        render_resource::{AsBindGroup, ShaderType},
    },
    shader::{Shader, ShaderRef},
};
use serde::Deserialize;

pub(crate) struct SceneMaterials;

const BANDS: Handle<Shader> = uuid_handle!("813a9271-343e-4c45-81b0-a8dfbd66bee2");
const DUOTONE: Handle<Shader> = uuid_handle!("606f69dc-969e-4ad8-8a75-70f1b2098834");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BandsProps {
    color: String,
    accent: String,
    frequency: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Bands {
    #[uniform(0)]
    color: Vec4,
    #[uniform(0)]
    accent: Vec4,
}

impl Material for Bands {
    fn fragment_shader() -> ShaderRef {
        BANDS.into()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DuotoneProps {
    dark: String,
    light: String,
    strength: f32,
}

#[derive(Component, ExtractComponent, ShaderType, Default, Clone, Copy)]
#[extract_app(RenderApp)]
struct Duotone {
    dark: Vec4,
    light: Vec4,
}

impl FullscreenMaterial for Duotone {
    fn fragment_shader() -> ShaderRef {
        DUOTONE.into()
    }
}

fn tint(hex: &str, parameter: f32) -> Result<Vec4, String> {
    let c = LinearRgba::from(crate::material::rgb(hex)?);
    Ok(Vec4::new(c.red, c.green, c.blue, parameter))
}

#[derive(Component, Deserialize)]
#[serde(deny_unknown_fields)]
struct Turntable {
    #[serde(default)]
    angle: f32,
    #[serde(default)]
    speed: f32,
}

fn spin(time: Res<Time>, mut items: Query<(&mut Turntable, &mut Transform)>) {
    for (mut turn, mut pose) in &mut items {
        if turn.speed != 0. {
            turn.angle =
                (turn.angle + turn.speed * time.delta_secs()).rem_euclid(std::f32::consts::TAU);
        }
        pose.rotation = Quat::from_rotation_y(turn.angle);
    }
}

impl Plugin for SceneMaterials {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        shaders
            .insert(
                BANDS.id(),
                Shader::from_wgsl(include_str!("bands.wgsl"), "nsh_bevy/bands.wgsl"),
            )
            .unwrap();
        shaders
            .insert(
                DUOTONE.id(),
                Shader::from_wgsl(include_str!("duotone.wgsl"), "nsh_bevy/duotone.wgsl"),
            )
            .unwrap();
        register_material(app, "bands", |p: BandsProps| {
            if !(0.01..=512.).contains(&p.frequency) {
                return Err("frequency must be between 0.01 and 512".into());
            }
            Ok(Bands {
                color: tint(&p.color, p.frequency)?,
                accent: tint(&p.accent, 1.)?,
            })
        });
        register_post_process(app, "duotone", |p: DuotoneProps| {
            if !(0.0..=1.).contains(&p.strength) {
                return Err("strength must be between 0 and 1".into());
            }
            Ok(Duotone {
                dark: tint(&p.dark, p.strength)?,
                light: tint(&p.light, 1.)?,
            })
        });
        register_component(app, "turntable", |p: Turntable| {
            if !p.angle.is_finite() || p.speed.abs() > 100. {
                return Err("Invalid turntable angle or speed".into());
            }
            Ok(p)
        });
        app.add_systems(Update, spin.after(crate::tween::advance));
        register_screen(app);
    }
}

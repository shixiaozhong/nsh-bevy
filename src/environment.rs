//! World-space lighting and reference geometry. Helpers never own pick targets.
use crate::material::rgb;
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Decoration {
    Ambient {
        color: String,
        brightness: f32,
    },
    Point {
        position: [f32; 3],
        color: String,
        intensity: f32,
        range: f32,
        shadows: bool,
    },
    Spot {
        position: [f32; 3],
        target: [f32; 3],
        color: String,
        intensity: f32,
        range: f32,
        angle: f32,
        shadows: bool,
    },
    Grid {
        size: f32,
        divisions: u32,
        y: f32,
        color: String,
    },
    Ground {
        size: f32,
        y: f32,
        color: String,
    },
    Axes {
        size: f32,
        position: [f32; 3],
    },
}

fn color(s: &str) -> Color {
    let c = rgb(s).expect("validated color");
    Color::linear_rgb(c.red, c.green, c.blue)
}

pub fn validate(specs: &[Decoration]) -> Result<(), String> {
    use Decoration::*;
    let mut ambient = false;
    let mut lights = 0;
    let mut shadow_passes = 0;
    for s in specs {
        let positive = |n: &f32| (0.001..=10000.).contains(n);
        let point = |p: &[f32; 3]| p.iter().all(|v| v.abs() <= 10000.);
        let valid = match s {
            Ambient { color, brightness } => {
                rgb(color)?;
                !std::mem::replace(&mut ambient, true) && (0.0..=100000.).contains(brightness)
            }
            Point {
                position,
                color,
                intensity,
                range,
                shadows,
            }
            | Spot {
                position,
                color,
                intensity,
                range,
                shadows,
                ..
            } => {
                rgb(color)?;
                lights += 1;
                if *shadows {
                    shadow_passes += if matches!(s, Point { .. }) { 6 } else { 1 };
                }
                let aim = match s {
                    Spot { target, angle, .. } => {
                        point(target)
                            && Vec3::from(*position).distance((*target).into()) > 0.001
                            && (0.01..=1.56).contains(angle)
                    }
                    _ => true,
                };
                point(position) && positive(range) && (0.0..=10000000.).contains(intensity) && aim
            }
            Ground { size, y, color } | Grid { size, y, color, .. } => {
                rgb(color)?;
                positive(size)
                    && y.abs() <= 10000.
                    && !matches!(s,Grid{divisions,..} if !(1..=256).contains(divisions))
            }
            Axes { size, position } => positive(size) && point(position),
        };
        if !valid {
            return Err(
                "Invalid light or helper parameters; check range, target, and ambient light count"
                    .into(),
            );
        }
    }
    if lights > 16 || shadow_passes > 12 || specs.len() > 32 {
        return Err("Local lights, shadow passes, or helpers exceed canvas limits".into());
    }
    Ok(())
}

#[derive(Default)]
pub struct Environment {
    specs: Vec<Decoration>,
    entities: Vec<Entity>,
}

impl Environment {
    pub fn apply(&mut self, world: &mut World, specs: Vec<Decoration>) {
        if self.specs == specs {
            return;
        }
        for entity in self.entities.drain(..) {
            world.despawn(entity);
        }
        let mut ambient = GlobalAmbientLight::default();
        for spec in &specs {
            use Decoration::*;
            let entity = match spec {
                Ambient {
                    brightness,
                    color: c,
                } => {
                    ambient.color = color(c);
                    ambient.brightness = *brightness;
                    continue;
                }
                Point {
                    position,
                    color: c,
                    intensity,
                    range,
                    shadows,
                } => world
                    .spawn((
                        PointLight {
                            color: color(c),
                            intensity: *intensity,
                            range: *range,
                            shadow_maps_enabled: *shadows,
                            ..default()
                        },
                        Transform::from_translation((*position).into()),
                    ))
                    .id(),
                Spot {
                    position,
                    target,
                    color: c,
                    intensity,
                    range,
                    angle,
                    shadows,
                } => world
                    .spawn((
                        SpotLight {
                            color: color(c),
                            intensity: *intensity,
                            range: *range,
                            shadow_maps_enabled: *shadows,
                            outer_angle: *angle,
                            inner_angle: *angle * 0.65,
                            ..default()
                        },
                        Transform::from_translation((*position).into())
                            .looking_at((*target).into(), Vec3::Y),
                    ))
                    .id(),
                Ground { size, y, color: c } => {
                    let mesh = world
                        .resource_mut::<Assets<Mesh>>()
                        .add(Plane3d::default().mesh().size(*size, *size));
                    let mat =
                        world
                            .resource_mut::<Assets<StandardMaterial>>()
                            .add(StandardMaterial {
                                base_color: color(c),
                                perceptual_roughness: 0.92,
                                ..default()
                            });
                    world
                        .spawn((
                            Mesh3d(mesh),
                            MeshMaterial3d(mat),
                            Transform::from_xyz(0., *y, 0.),
                            NotShadowCaster,
                        ))
                        .id()
                }
                Grid {
                    size,
                    divisions,
                    y,
                    color: c,
                } => {
                    let h = size * 0.5;
                    let mut points = Vec::new();
                    for i in 0..=*divisions {
                        let p = *size * i as f32 / *divisions as f32 - h;
                        points.extend_from_slice(&[
                            [-h, *y, p],
                            [h, *y, p],
                            [p, *y, -h],
                            [p, *y, h],
                        ]);
                    }
                    lines(world, points, vec![], color(c))
                }
                Axes { size, position } => {
                    let mut points = Vec::new();
                    let mut colors = Vec::new();
                    for (axis, col) in [
                        (Vec3::X, [1., 0.14, 0.09, 1.]),
                        (Vec3::Y, [0.1, 0.95, 0.32, 1.]),
                        (Vec3::Z, [0.12, 0.42, 1., 1.]),
                    ] {
                        points
                            .extend([*position, (Vec3::from(*position) + axis * *size).to_array()]);
                        colors.extend([col, col]);
                    }
                    lines(world, points, colors, Color::WHITE)
                }
            };
            self.entities.push(entity);
        }
        world.insert_resource(ambient);
        self.specs = specs;
    }
}

fn lines(
    world: &mut World,
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    base_color: Color,
) -> Entity {
    let mut mesh = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
    if !colors.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let mat = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color,
            unlit: true,
            ..default()
        });
    world
        .spawn((Mesh3d(mesh), MeshMaterial3d(mat), NotShadowCaster))
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_degenerate_helpers_and_bad_lights() {
        let grid = Decoration::Grid {
            size: 10.,
            divisions: 0,
            y: 0.,
            color: "#113355".into(),
        };
        assert!(validate(&[grid]).is_err());
        let ambient = || Decoration::Ambient {
            brightness: 400.,
            color: "#ffffff".into(),
        };
        assert!(validate(&[ambient(), ambient()]).is_err());
        assert!(
            validate(&[Decoration::Spot {
                position: [0.; 3],
                target: [0.; 3],
                intensity: 100.,
                range: 10.,
                angle: 0.5,
                color: "#ff7700".into(),
                shadows: false
            }])
            .is_err()
        );
    }
}

//! NativeComponent adapters for Rapier and Sprinkles. NSH owns the outer frame loop.
#[cfg(feature = "physics")]
use crate::extensions::register_component;
#[cfg(any(feature = "physics", feature = "particles"))]
use crate::extensions::{Kind, define};
use bevy::prelude::*;
#[cfg(feature = "physics")]
use bevy_rapier3d::prelude::*;
#[cfg(feature = "particles")]
use bevy_sprinkles::prelude::*;
#[cfg(any(feature = "physics", feature = "particles"))]
use serde::Deserialize;

#[derive(Default, Resource)]
pub(crate) struct Active(pub bool);

fn entity_kind(entity: EntityRef<'_>, graph: &crate::graph::Graph, id: u32) -> &'static str {
    #[cfg(feature = "physics")]
    if let Some(body) = entity.get::<RigidBody>() {
        return if *body == RigidBody::Fixed {
            "fixed"
        } else {
            "dynamic"
        };
    }
    #[cfg(feature = "particles")]
    if entity.contains::<Emitter>() {
        return "particles";
    }
    #[cfg(feature = "physics")]
    if entity.contains::<Physics>() {
        return "physics";
    }
    if graph.groups.contains_key(&id) {
        "group"
    } else if graph.batches.contains_key(&id) {
        "instances"
    } else if entity.contains::<Mesh3d>() {
        "mesh"
    } else {
        "model"
    }
}

pub fn inspect(world: &mut World, graph: &crate::graph::Graph) -> serde_json::Value {
    use crate::picking::Target;
    let mut query = world.query::<(Entity, &Target, &GlobalTransform)>();
    let mut objects = Vec::new();
    for (entity, target, transform) in query.iter(world) {
        let id = target.0;
        let entity = world.entity(entity);
        let kind = entity_kind(entity, graph, id);
        let mut item = serde_json::json!({
            "id":id,"kind":kind,"position":transform.translation().to_array(),
            "visible":entity.get::<InheritedVisibility>().is_none_or(|v|v.get())
        });
        if let Some(parent) = entity
            .get::<ChildOf>()
            .and_then(|p| world.get::<Target>(p.parent()))
        {
            item["parent"] = parent.0.into();
        }
        #[cfg(feature = "physics")]
        if let Some(v) = entity.get::<Velocity>() {
            item["velocity"] = v.linear.to_array().into();
        }
        #[cfg(feature = "physics")]
        if let Some(s) = entity.get::<Sleeping>() {
            item["sleeping"] = s.sleeping.into();
        }
        objects.push(item);
    }
    objects.sort_unstable_by_key(|item| item["id"].as_u64());
    objects.into()
}

#[cfg(feature = "physics")]
#[derive(Component, Deserialize)]
#[serde(deny_unknown_fields)]
struct Physics {
    gravity: [f32; 3],
    paused: bool,
}

#[cfg(feature = "physics")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    fixed: bool,
    size: [f32; 3],
    radius: Option<f32>,
    velocity: [f32; 3],
    angular: [f32; 3],
    restitution: f32,
    friction: f32,
    #[serde(rename = "reset")]
    _reset: u32,
}

#[cfg(feature = "physics")]
#[derive(Component)]
struct Origin(Transform);

// Scene updates replay every group. Only teleport when the declared pose changes.
#[cfg(feature = "physics")]
pub fn keep_pose(world: &mut World, entity: Entity, pose: Transform, parent: Entity) -> bool {
    let same_parent = world.get::<ChildOf>(entity).map(ChildOf::parent) == Some(parent);
    let Some(mut origin) = world.get_mut::<Origin>(entity) else {
        return false;
    };
    if same_parent && origin.0 == pose {
        return true;
    }
    origin.0 = pose;
    if let Some(mut sleeping) = world.get_mut::<Sleeping>(entity) {
        sleeping.sleeping = false;
    }
    false
}

#[cfg(not(feature = "physics"))]
pub fn keep_pose(_world: &mut World, _entity: Entity, _pose: Transform, _parent: Entity) -> bool {
    false
}

#[cfg(any(feature = "physics", feature = "particles"))]
fn bounded(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.abs() <= 1000.)
}

#[cfg(feature = "physics")]
fn configure(
    settings: Query<&Physics>,
    bodies: Query<(), With<Origin>>,
    mut contexts: Query<&mut RapierConfiguration>,
) {
    let settings = settings.iter().next();
    let gravity = settings.map_or(Vec3::new(0., -9.81, 0.), |s| s.gravity.into());
    let active = !bodies.is_empty() && !settings.is_some_and(|s| s.paused);
    for mut context in &mut contexts {
        if context.gravity != gravity {
            context.gravity = gravity;
        }
        if context.physics_pipeline_active != active {
            context.physics_pipeline_active = active;
        }
    }
}

#[cfg(feature = "particles")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Particles {
    count: u32,
    looping: bool,
    lifetime: f32,
    speed: f32,
    radius: f32,
    size: f32,
    acceleration: [f32; 3],
    color: String,
    seed: u32,
    #[serde(rename = "restart")]
    _restart: u32,
}

#[cfg(feature = "particles")]
#[derive(Component)]
struct Emitter {
    child: Entity,
    playing: bool,
}

#[cfg(feature = "particles")]
impl Particles {
    fn validate(self) -> Result<(Self, Vec4), String> {
        if !(1..=8192).contains(&self.count)
            || !(0.05..=60.).contains(&self.lifetime)
            || !(0.0..=1000.).contains(&self.speed)
            || !(0.001..=1000.).contains(&self.radius)
            || !(0.001..=100.).contains(&self.size)
            || !bounded(self.acceleration)
        {
            return Err("Particle count, speed, lifetime, or size out of range".into());
        }
        let c = LinearRgba::from(crate::material::rgb(&self.color)?);
        Ok((self, Vec4::new(c.red, c.green, c.blue, 1.)))
    }

    fn asset(&self, color: Vec4) -> ParticlesAsset {
        let mut emitter = EmitterData::default();
        emitter.time.lifetime = self.lifetime;
        emitter.time.fixed_seed = Some(self.seed);
        emitter.time.one_shot = !self.looping;
        emitter.time.explosiveness = if self.looping { 0. } else { 1. };
        emitter.emission.particles_amount = self.count;
        emitter.emission.shape = EmissionShape::Sphere {
            radius: self.radius,
        };
        emitter.velocities.initial_velocity = ParticleRange::new(self.speed, self.speed);
        emitter.velocities.spread = 180.;
        emitter.accelerations.gravity = self.acceleration.into();
        emitter.scale.range = ParticleRange::new(self.size, self.size);
        emitter.colors.initial_color = SolidOrGradientColor::Solid {
            color: color.to_array(),
        };
        emitter.draw_pass.mesh = ParticleMesh::default_quad();
        emitter.draw_pass.transform_align = Some(TransformAlign::Billboard);
        emitter.draw_pass.shadow_caster = false;
        let travel = self.speed * self.lifetime
            + Vec3::from(self.acceleration).length() * self.lifetime.powi(2) * 0.5;
        emitter.draw_pass.visibility_aabb.half_extents =
            bevy::math::Vec3A::splat(self.radius + self.size + travel);
        ParticlesAsset::new(
            "nsh-emitter".into(),
            ParticlesDimension::D3,
            default(),
            vec![emitter],
            vec![],
            false,
            default(),
        )
    }
}

#[cfg(any(feature = "physics", feature = "particles"))]
fn activity(
    #[cfg(feature = "physics")] settings: Query<&Physics>,
    #[cfg(feature = "physics")] bodies: Query<(&RigidBody, &Sleeping), With<Origin>>,
    #[cfg(feature = "particles")] emitters: Query<&Emitter>,
    mut active: ResMut<Active>,
) {
    let mut running = false;
    #[cfg(feature = "particles")]
    {
        running |= emitters.iter().any(|effect| effect.playing);
    }
    #[cfg(feature = "physics")]
    {
        let paused = settings.iter().any(|p| p.paused);
        running |= !paused
            && bodies
                .iter()
                .any(|(body, sleep)| *body == RigidBody::Dynamic && !sleep.sleeping);
    }
    active.0 = running;
}

pub struct Simulation;
impl Plugin for Simulation {
    fn build(&self, app: &mut App) {
        app.init_resource::<Active>();
        #[cfg(any(feature = "physics", feature = "particles"))]
        app.add_systems(Last, activity);
        #[cfg(feature = "physics")]
        {
            app.add_plugins(RapierPhysicsPlugin::<NoUserData>::default())
                .insert_resource(TimestepMode::Variable {
                    max_dt: 1. / 30.,
                    time_scale: 1.,
                    substeps: 2,
                })
                .add_systems(Update, configure);
            register_component(app, "physics", |s: Physics| {
                if !bounded(s.gravity) {
                    return Err("Invalid gravity vector".into());
                }
                Ok(s)
            });
            define(
                app,
                Kind::Component,
                "rigidBody",
                |p: Body| {
                    if !p.size.iter().all(|v| (0.001..=1000.).contains(v))
                        || p.radius.is_some_and(|v| !(0.001..=1000.).contains(&v))
                        || !bounded(p.velocity)
                        || !bounded(p.angular)
                        || !(0.0..=1.).contains(&p.restitution)
                        || !(0.0..=10.).contains(&p.friction)
                    {
                        return Err("Invalid rigid body shape or motion parameters".into());
                    }
                    Ok(p)
                },
                |world, e, p| {
                    let pose = world
                        .get::<Origin>(e)
                        .map_or_else(|| *world.get::<Transform>(e).unwrap(), |origin| origin.0);
                    let collider = match p.radius {
                        Some(r) => Collider::ball(r),
                        None => Collider::cuboid(p.size[0] * 0.5, p.size[1] * 0.5, p.size[2] * 0.5),
                    };
                    world.entity_mut(e).insert((
                        Origin(pose),
                        pose,
                        if p.fixed {
                            RigidBody::Fixed
                        } else {
                            RigidBody::Dynamic
                        },
                        collider,
                        Restitution::coefficient(p.restitution),
                        Friction::coefficient(p.friction),
                        Sleeping::default(),
                        Velocity {
                            linear: p.velocity.into(),
                            angular: p.angular.into(),
                        },
                    ));
                    Box::new(|world, e| {
                        if let Ok(mut entity) = world.get_entity_mut(e) {
                            entity.remove::<(
                                Origin,
                                RigidBody,
                                Collider,
                                Restitution,
                                Friction,
                                Sleeping,
                                Velocity,
                            )>();
                        }
                    })
                },
            );
        }
        #[cfg(feature = "particles")]
        {
            app.add_plugins(SprinklesPlugin);
            define(
                app,
                Kind::Component,
                "particles",
                Particles::validate,
                |world, e, (p, color)| {
                    if let Some(old) = world.get::<Emitter>(e) {
                        world.despawn(old.child);
                    }
                    let handle = world
                        .resource_mut::<Assets<ParticlesAsset>>()
                        .add(p.asset(color));
                    let child = world
                        .spawn((Particles3d(handle), ChildOf(e)))
                        .observe(move |_: On<Finished>, mut effects: Query<&mut Emitter>| {
                            if let Ok(mut effect) = effects.get_mut(e) {
                                effect.playing = false;
                            }
                        })
                        .id();
                    world.entity_mut(e).insert(Emitter {
                        child,
                        playing: true,
                    });
                    Box::new(move |world, e| {
                        if let Ok(mut entity) = world.get_entity_mut(e) {
                            entity.remove::<Emitter>();
                            world.despawn(child);
                        }
                    })
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "physics")]
    #[test]
    fn unrelated_updates_preserve_dynamic_transforms_and_sleep() {
        let mut world = World::new();
        let parent = world.spawn_empty().id();
        let initial = Transform::from_xyz(0., 2., 0.);
        let entity = world
            .spawn((
                ChildOf(parent),
                Origin(initial),
                Transform::IDENTITY,
                Sleeping {
                    sleeping: true,
                    ..default()
                },
            ))
            .id();
        assert!(keep_pose(&mut world, entity, initial, parent));
        assert!(world.get::<Sleeping>(entity).unwrap().sleeping);
        let next = Transform::from_xyz(1., 1., 1.);
        assert!(!keep_pose(&mut world, entity, next, parent));
        assert_eq!(world.get::<Origin>(entity).unwrap().0, next);
        assert!(!world.get::<Sleeping>(entity).unwrap().sleeping);
    }

    #[cfg(not(feature = "physics"))]
    #[test]
    fn keep_pose_is_noop_without_physics_feature() {
        let mut world = World::new();
        let parent = world.spawn_empty().id();
        let entity = world.spawn(Transform::IDENTITY).id();
        assert!(!keep_pose(&mut world, entity, Transform::IDENTITY, parent));
    }

    #[cfg(feature = "particles")]
    #[test]
    fn single_bursts_and_looping_emitters_use_distinct_spawning_modes() {
        for looping in [false, true] {
            let mut spec = Particles {
                count: 40,
                looping,
                lifetime: 1.,
                speed: 1.,
                radius: 0.2,
                size: 0.1,
                acceleration: [0.; 3],
                color: "#223344".into(),
                seed: 42,
                _restart: 0,
            };
            let asset = spec.asset(Vec4::ONE);
            let emitter = &asset.emitters[0];
            assert_eq!(emitter.time.one_shot, !looping);
            assert_eq!(emitter.time.fixed_seed, Some(42));
            assert_eq!(emitter.emission.particles_amount, 40);
            spec.count = 8193;
            assert!(spec.validate().is_err());
        }
    }
}

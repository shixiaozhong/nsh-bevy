//! Interpolate the root of a logical object, leaving glTF animation tracks alone.
use bevy::{animation::animatable::Animatable, prelude::*};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Transition {
    pub duration_ms: u32,
    easing: Easing,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Easing {
    Linear,
    CubicInOut,
}

#[derive(Component)]
pub(crate) struct Tween {
    from: Transform,
    to: Transform,
    transition: Transition,
    started: Option<std::time::Duration>,
}

#[derive(Resource, Default)]
pub(crate) struct Active(pub bool);

pub(crate) fn sync(
    world: &mut World,
    entity: Entity,
    parent: impl Into<Option<Entity>>,
    to: Transform,
    transition: Option<Transition>,
) {
    let mut node = world.entity_mut(entity);
    let parent = parent.into();
    let same_parent = node.get::<ChildOf>().map(ChildOf::parent) == parent;
    if same_parent {
        // An unrelated scene patch can replay the target while the displayed pose
        // is still between endpoints. It must not restart or finish the tween.
        if node
            .get::<Tween>()
            .is_some_and(|t| t.to == to && Some(t.transition) == transition)
        {
            return;
        }
        if let Some(from) = node.get::<Transform>().copied() {
            if from == to {
                if node.contains::<Tween>() {
                    node.remove::<Tween>();
                }
                return;
            }
            // A zero scale would make the inverse transform used for picking singular.
            if let Some(transition) = transition
                && from.scale.signum() == to.scale.signum()
            {
                node.insert(Tween {
                    from,
                    to,
                    transition,
                    started: None,
                });
                return;
            }
        }
    } else if let Some(parent) = parent {
        node.insert(ChildOf(parent));
    }
    node.remove::<Tween>().insert(to);
}

pub(crate) fn advance(
    mut commands: Commands,
    time: Res<Time>,
    mut active: ResMut<Active>,
    mut query: Query<(Entity, &mut Transform, &mut Tween)>,
) {
    active.0 = false;
    for (entity, mut pose, mut tween) in &mut query {
        // Start at the first rendered frame, excluding any time spent idle.
        let start = *tween.started.get_or_insert(time.elapsed());
        let elapsed = time.elapsed().saturating_sub(start);
        let t = elapsed.as_secs_f32() * 1000. / tween.transition.duration_ms as f32;
        if t >= 1. {
            *pose = tween.to;
            commands.entity(entity).remove::<Tween>();
        } else {
            let ease = match tween.transition.easing {
                Easing::Linear => EaseFunction::Linear,
                Easing::CubicInOut => EaseFunction::CubicInOut,
            };
            *pose = Transform::interpolate(&tween.from, &tween.to, ease.sample_clamped(t));
            active.0 = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const LINEAR: Transition = Transition {
        duration_ms: 1000,
        easing: Easing::Linear,
    };

    #[test]
    fn retargets_from_displayed_pose_and_sleeps_at_endpoint() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Active>()
            .add_systems(Update, advance);
        let parent = app.world_mut().spawn_empty().id();
        let entity = app
            .world_mut()
            .spawn((Transform::IDENTITY, ChildOf(parent)))
            .id();
        let step = |app: &mut App, ms| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(ms));
            app.update();
            *app.world().get::<Transform>(entity).unwrap()
        };
        let target = Transform::from_xyz(4., 0., 0.);
        sync(app.world_mut(), entity, parent, target, Some(LINEAR));
        assert_eq!(step(&mut app, 8000), Transform::IDENTITY);
        assert_eq!(step(&mut app, 250).translation.x, 1.);
        sync(app.world_mut(), entity, parent, target, Some(LINEAR));
        assert_eq!(step(&mut app, 250).translation.x, 2.);
        let end = Transform::from_scale(Vec3::splat(2.)).with_rotation(Quat::from_rotation_y(1.));
        sync(app.world_mut(), entity, parent, end, Some(LINEAR));
        assert_eq!(step(&mut app, 10).translation.x, 2.);
        let mid = step(&mut app, 500);
        assert_eq!(mid.translation.x, 1.);
        assert_eq!(mid.scale, Vec3::splat(1.5));
        assert!(mid.rotation.abs_diff_eq(Quat::from_rotation_y(0.5), 1e-5));
        assert!(app.world().resource::<Active>().0);
        assert_eq!(step(&mut app, 500), end);
        assert!(!app.world().resource::<Active>().0);
        assert!(app.world().get::<Tween>(entity).is_none());
    }

    #[test]
    fn immediate_edits_and_mirroring_cancel_active_tweens() {
        let mut world = World::new();
        let parent = world.spawn_empty().id();
        let entity = world.spawn((Transform::IDENTITY, ChildOf(parent))).id();
        let target = Transform::from_xyz(1., 2., 3.);
        sync(&mut world, entity, parent, target, Some(LINEAR));
        sync(&mut world, entity, parent, target, None);
        assert_eq!(world.get::<Transform>(entity), Some(&target));
        assert!(world.get::<Tween>(entity).is_none());
        let mirror = Transform::from_scale(Vec3::new(1., -1., 1.));
        sync(&mut world, entity, parent, mirror, Some(LINEAR));
        assert_eq!(world.get::<Transform>(entity), Some(&mirror));
        assert!(world.get::<Tween>(entity).is_none());
    }
}

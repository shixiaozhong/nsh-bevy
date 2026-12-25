//! Bind only the AnimationPlayers spawned for this glTF instance.
use bevy::{animation::RepeatAnimation, prelude::*, world_serialization::WorldInstance};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Clip {
    Name(String),
    Index(usize),
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Playback {
    clip: Clip,
    playing: bool,
    #[serde(rename = "loop")]
    looping: bool,
    speed: f32,
    restart: u32,
    #[serde(default, rename = "fadeMs")]
    fade_ms: u32,
    time: Option<f32>,
}

impl Playback {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.01..=16.).contains(&self.speed) {
            return Err("Animation speed must be between 0.01 and 16".into());
        }
        if self.fade_ms > 60000 || self.time.is_some_and(|t| !t.is_finite() || t < 0.) {
            return Err(
                "Animation seek time cannot be negative and fadeMs must be at most 60000".into(),
            );
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Player {
    players: Vec<Entity>,
    tracks: Vec<(String, Handle<AnimationClip>)>,
    current: Option<Playback>,
    node: Option<AnimationNodeIndex>,
    nodes: Vec<AnimationNodeIndex>,
}

impl Player {
    pub fn load(&mut self, world: &World, root: Entity, asset: &Handle<Gltf>) -> Vec<String> {
        let gltf = world.resource::<Assets<Gltf>>().get(asset).expect("loaded");
        let instance = world.get::<WorldInstance>(root).expect("ready");
        self.players = world
            .resource::<WorldInstanceSpawner>()
            .iter_instance_entities(**instance)
            .filter(|e| world.get::<AnimationPlayer>(*e).is_some())
            .collect();
        self.tracks = gltf
            .animations
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let name = gltf
                    .named_animations
                    .iter()
                    .find(|(_, clip)| *clip == h)
                    .map(|(name, _)| name.to_string())
                    .unwrap_or_else(|| format!("Animation{i}"));
                (name, h.clone())
            })
            .collect();
        self.tracks.iter().map(|(n, _)| n.clone()).collect()
    }

    pub fn running(&self, world: &World) -> bool {
        self.current.as_ref().is_some_and(|p| p.playing)
            && self.players.iter().any(|e| {
                world
                    .get::<AnimationPlayer>(*e)
                    .is_some_and(|p| !p.all_finished())
            })
    }

    // Return true when changing clips so unanimated channels regain their rest pose.
    pub fn sync(&mut self, world: &mut World, next: Option<&Playback>) -> Result<bool, String> {
        if self.current.as_ref() == next {
            return Ok(false);
        }
        let Some(settings) = next else {
            for e in &self.players {
                world
                    .get_mut::<AnimationPlayer>(*e)
                    .expect("live player")
                    .stop_all();
                world
                    .entity_mut(*e)
                    .remove::<(AnimationGraphHandle, AnimationTransitions)>();
            }
            self.node = None;
            self.nodes.clear();
            self.current = None;
            return Ok(true);
        };
        let index = match &settings.clip {
            Clip::Name(name) => self.tracks.iter().position(|(n, _)| n == name),
            Clip::Index(i) => (*i < self.tracks.len()).then_some(*i),
        }
        .ok_or_else(|| format!("Animation clip not found: {:?}", settings.clip))?;
        if self.players.is_empty() {
            return Err("Current scene has no animation player".into());
        }
        if self.nodes.is_empty() {
            let (graph, nodes) =
                AnimationGraph::from_clips(self.tracks.iter().map(|(_, clip)| clip.clone()));
            self.nodes = nodes;
            let handle = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
            for e in &self.players {
                world.entity_mut(*e).insert((
                    AnimationGraphHandle(handle.clone()),
                    AnimationTransitions::new(),
                ));
            }
        }
        let node = self.nodes[index];
        let change = self.node != Some(node);
        let prev = self.current.as_ref();
        let restart = prev.is_some_and(|p| p.restart != settings.restart);
        let fade =
            change && settings.playing && prev.is_some_and(|p| p.playing) && settings.fade_ms > 0;
        let seek = settings
            .time
            .filter(|_| change || restart || prev.is_none_or(|p| p.time != settings.time))
            .map(|t| {
                world
                    .get_resource::<Assets<AnimationClip>>()
                    .and_then(|a| a.get(&self.tracks[index].1))
                    .map_or(t, |clip| t.min(clip.duration()))
            });
        let mut query = world.query::<(&mut AnimationPlayer, &mut AnimationTransitions)>();
        for e in &self.players {
            let (mut player, mut transitions) = query.get_mut(world, *e).expect("live player");
            // Finish an in-flight blend on pause so a demand-driven canvas can sleep.
            let pause_blend = !settings.playing && player.playing_animations().count() > 1;
            let position = player
                .animation(node)
                .filter(|_| pause_blend && !change && !restart)
                .map(|a| a.seek_time());
            let active = if fade {
                transitions.play(
                    &mut player,
                    node,
                    std::time::Duration::from_millis(settings.fade_ms.into()),
                )
            } else if change || restart || pause_blend {
                player.stop_all();
                *transitions = AnimationTransitions::new();
                transitions.play(&mut player, node, std::time::Duration::ZERO)
            } else {
                player.animation_mut(node).expect("bound clip")
            };
            if let Some(t) = seek.or(position) {
                active.replay();
                active.set_seek_time(t);
            }
            active
                .set_speed(settings.speed)
                .set_repeat(if settings.looping {
                    RepeatAnimation::Forever
                } else {
                    RepeatAnimation::Never
                });
            if settings.playing {
                active.resume();
            } else {
                active.pause();
            }
        }
        self.node = Some(node);
        self.current = Some(settings.clone());
        Ok(change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_retains_time_and_releases_the_graph() {
        let mut world = World::new();
        world.init_resource::<Assets<AnimationGraph>>();
        let entity = world.spawn(AnimationPlayer::default()).id();
        let mut controller = Player {
            players: vec![entity],
            tracks: vec![
                ("Lift".into(), Handle::default()),
                ("Drop".into(), Handle::default()),
            ],
            ..default()
        };
        let mut settings = Playback {
            clip: Clip::Index(0),
            playing: true,
            speed: 1.,
            looping: true,
            restart: 0,
            fade_ms: 0,
            time: None,
        };
        assert!(controller.sync(&mut world, Some(&settings)).unwrap());
        let node = controller.node.unwrap();
        world
            .get_mut::<AnimationPlayer>(entity)
            .unwrap()
            .animation_mut(node)
            .unwrap()
            .set_seek_time(0.6);
        settings.playing = false;
        settings.speed = 2.;
        assert!(!controller.sync(&mut world, Some(&settings)).unwrap());
        let player = world
            .get::<AnimationPlayer>(entity)
            .unwrap()
            .animation(node)
            .unwrap();
        assert!(player.is_paused());
        assert_eq!(player.seek_time(), 0.6);
        assert_eq!(player.speed(), 2.);
        assert!(!controller.running(&world));
        settings.restart += 1;
        settings.playing = true;
        settings.looping = false;
        controller.sync(&mut world, Some(&settings)).unwrap();
        let player = world
            .get::<AnimationPlayer>(entity)
            .unwrap()
            .animation(node)
            .unwrap();
        assert_eq!(player.seek_time(), 0.);
        assert!(matches!(player.repeat_mode(), RepeatAnimation::Never));
        settings.clip = Clip::Name("Drop".into());
        settings.time = Some(0.3);
        settings.fade_ms = 500;
        assert!(controller.sync(&mut world, Some(&settings)).unwrap());
        let player = world.get::<AnimationPlayer>(entity).unwrap();
        assert_eq!(player.playing_animations().count(), 2);
        // Sample Bevy's actual transition system halfway through the blend.
        use bevy::ecs::system::RunSystemOnce;
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(250));
        world.insert_resource(time);
        world
            .run_system_once(bevy::animation::transition::advance_transitions)
            .unwrap();
        let player = world.get::<AnimationPlayer>(entity).unwrap();
        assert_eq!(player.animation(node).unwrap().weight(), 0.5);
        assert_eq!(
            player.animation(controller.node.unwrap()).unwrap().weight(),
            0.5
        );
        assert_eq!(
            player
                .animation(controller.node.unwrap())
                .unwrap()
                .seek_time(),
            0.3
        );
        settings.playing = false;
        controller.sync(&mut world, Some(&settings)).unwrap();
        let player = world.get::<AnimationPlayer>(entity).unwrap();
        assert_eq!(player.playing_animations().count(), 1);
        assert_eq!(
            player
                .animation(controller.node.unwrap())
                .unwrap()
                .seek_time(),
            0.3
        );
        settings.time = Some(0.8);
        controller.sync(&mut world, Some(&settings)).unwrap();
        assert_eq!(
            world
                .get::<AnimationPlayer>(entity)
                .unwrap()
                .animation(controller.node.unwrap())
                .unwrap()
                .seek_time(),
            0.8
        );
        settings.fade_ms = 60001;
        assert!(settings.validate().is_err());
        settings.clip = Clip::Name("bad clip".into());
        assert!(controller.sync(&mut world, Some(&settings)).is_err());
        assert!(controller.sync(&mut world, None).unwrap());
        assert!(world.get::<AnimationGraphHandle>(entity).is_none());
    }
}

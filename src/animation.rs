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
}

impl Playback {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.01..=16.).contains(&self.speed) {
            return Err("动画速度应为 0.01 到 16".into());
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
                world.entity_mut(*e).remove::<AnimationGraphHandle>();
            }
            self.node = None;
            self.current = None;
            return Ok(true);
        };
        let change = self
            .current
            .as_ref()
            .is_none_or(|p| p.clip != settings.clip);
        if change {
            let (_, clip) = match &settings.clip {
                Clip::Name(name) => self.tracks.iter().find(|(n, _)| n == name),
                Clip::Index(i) => self.tracks.get(*i),
            }
            .ok_or_else(|| format!("找不到动画片段：{:?}", settings.clip))?;
            if self.players.is_empty() {
                return Err("当前场景没有动画播放器".into());
            }
            let (graph, node) = AnimationGraph::from_clip(clip.clone());
            let handle = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
            self.node = Some(node);
            for e in &self.players {
                world
                    .entity_mut(*e)
                    .insert(AnimationGraphHandle(handle.clone()));
                world
                    .get_mut::<AnimationPlayer>(*e)
                    .expect("live player")
                    .stop_all();
            }
        }
        for e in &self.players {
            let mut player = world.get_mut::<AnimationPlayer>(*e).expect("live player");
            let active = player.play(self.node.expect("bound clip"));
            if self
                .current
                .as_ref()
                .is_some_and(|p| p.restart != settings.restart)
            {
                active.replay();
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
            tracks: vec![("Lift".into(), Handle::default())],
            ..default()
        };
        let mut settings = Playback {
            clip: Clip::Index(0),
            playing: true,
            speed: 1.,
            looping: true,
            restart: 0,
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
        settings.clip = Clip::Name("bad clip".into());
        assert!(controller.sync(&mut world, Some(&settings)).is_err());
        assert!(controller.sync(&mut world, None).unwrap());
        assert!(world.get::<AnimationGraphHandle>(entity).is_none());
    }
}

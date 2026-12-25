//! Each instance owns its hierarchy; Bevy shares the underlying file assets.
use crate::animation::{Playback, Player};
use crate::nodes::{Override, Parts};
use bevy::{
    asset::{LoadState, RecursiveDependencyLoadState},
    gltf::GltfLoaderSettings,
    prelude::*,
    world_serialization::WorldInstance,
};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub src: String,
    pub scene: Option<usize>,
}

pub(crate) fn resolve_path(path: &str) -> &str {
    let Some(rest) = path.strip_prefix("asset:/") else {
        return path;
    };
    let rest = rest.trim_start_matches('/');
    #[cfg(not(target_arch = "wasm32"))]
    {
        rest.strip_prefix("assets/").unwrap_or(rest)
    }
    #[cfg(target_arch = "wasm32")]
    {
        rest
    }
}

impl Source {
    pub fn validate(&self) -> Result<(), String> {
        let path = self
            .src
            .strip_prefix("asset:/")
            .map(|rest| rest.trim_start_matches('/'))
            .unwrap_or(&self.src);
        if path.len() > 512
            || path.contains([':', '#', '?', '\\', '\0'])
            || path
                .split('/')
                .any(|part| matches!(part, "" | "." | "..") || part.ends_with([' ', '.']))
            || !matches!(path.rsplit_once('.'), Some((_, "gltf" | "glb")))
        {
            return Err("GLTFModel requires a relative .glb or .gltf path inside assets".into());
        }
        Ok(())
    }
}

pub struct Model {
    pub entity: Entity,
    pub source: Source,
    asset: Handle<Gltf>,
    parts: Option<Parts>,
    overrides: Vec<Override>,
    dirty: bool,
    failed: Option<String>,
    animation: Option<Playback>,
    pub player: Player,
}

pub(crate) fn request(world: &World, path: &str) -> Handle<Gltf> {
    world
        .resource::<AssetServer>()
        .load_builder()
        .with_settings(|settings: &mut GltfLoaderSettings| {
            settings.load_cameras = false;
            settings.load_lights = false;
        })
        .load(resolve_path(path).to_owned())
}

pub(crate) fn ready(world: &World, asset: &Handle<Gltf>, path: &str) -> Result<bool, String> {
    let server = world.resource::<AssetServer>();
    match server.get_load_states(asset.id()) {
        Some((LoadState::Failed(error), _, _))
        | Some((_, _, RecursiveDependencyLoadState::Failed(error))) => {
            log::error!("GLTFModel {path}: {error}");
            Err(format!(
                "Failed to load {path}; check the model and its dependencies"
            ))
        }
        _ if !server.is_loaded_with_dependencies(asset.id()) => Ok(false),
        _ => Ok(true),
    }
}

impl Model {
    pub fn spawn(world: &mut World, source: Source, parent: Entity, transform: Transform) -> Self {
        let asset = request(world, &source.src);
        let entity = world
            .spawn((transform, Visibility::default(), ChildOf(parent)))
            .id();
        Self {
            entity,
            source,
            asset,
            parts: None,
            overrides: vec![],
            dirty: false,
            failed: None,
            animation: None,
            player: Player::default(),
        }
    }

    pub fn configure(&mut self, items: Vec<Override>, animation: Option<Playback>) {
        self.animation = animation;
        if self.overrides != items {
            self.overrides = items;
            self.dirty = true;
        }
    }

    pub fn poll(
        &mut self,
        world: &mut World,
        id: u32,
        events: &mut Vec<Value>,
    ) -> Result<bool, String> {
        if let Some(e) = &self.failed {
            return Err(e.clone());
        }
        if self.parts.is_none() {
            let mut event = json!({"id":id,"src":self.source.src,"scene":self.source.scene});
            match self.load(world) {
                Ok(false) => return Ok(false),
                Err(e) => {
                    event["error"] = json!(e);
                    events.push(event);
                    self.failed = Some(e.clone());
                    return Err(e);
                }
                Ok(true) => {
                    let parts = Parts::read(world, self.entity);
                    event["animations"] = json!(self.player.load(world, self.entity, &self.asset));
                    event["nodes"] = json!(parts.describe());
                    events.push(event);
                    self.parts = Some(parts);
                }
            }
        }
        self.dirty |= self.player.sync(world, self.animation.as_ref())?;
        if self.dirty {
            self.parts
                .as_mut()
                .expect("loaded")
                .apply(world, &self.overrides)?;
            self.dirty = false;
        }
        Ok(true)
    }

    fn load(&self, world: &mut World) -> Result<bool, String> {
        let path = &self.source.src;
        if !ready(world, &self.asset, path)? {
            return Ok(false);
        }
        if world.get::<WorldAssetRoot>(self.entity).is_none() {
            let gltf = world
                .resource::<Assets<Gltf>>()
                .get(&self.asset)
                .ok_or_else(|| format!("Model not found: {path}"))?;
            let scene = match self.source.scene {
                Some(i) => gltf.scenes.get(i),
                None => gltf.default_scene.as_ref().or_else(|| gltf.scenes.first()),
            }
            .ok_or_else(|| format!("Requested scene not found in model: {path}"))?;
            let root = WorldAssetRoot(scene.clone());
            world.entity_mut(self.entity).insert(root);
        }
        let ready = world
            .get::<WorldInstance>(self.entity)
            .is_some_and(|instance| {
                world
                    .resource::<WorldInstanceSpawner>()
                    .instance_is_ready(**instance)
            });
        Ok(ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_accepts_model_paths_in_the_asset_directory() {
        for src in [
            "../a.glb",
            "/a.gltf",
            "C:/a.glb",
            "a\\b.glb",
            "a.glb#Scene0",
            "a.bin",
            "x/../a.glb",
        ] {
            assert!(
                Source {
                    src: src.into(),
                    scene: None
                }
                .validate()
                .is_err(),
                "{src}"
            );
        }
        assert!(
            Source {
                src: "models/ship-alpha.glb".into(),
                scene: Some(1)
            }
            .validate()
            .is_ok()
        );
        assert!(
            Source {
                src: "asset:/assets/pump.glb".into(),
                scene: None
            }
            .validate()
            .is_ok()
        );
        assert!(
            Source {
                src: "asset:/../pump.glb".into(),
                scene: None
            }
            .validate()
            .is_err()
        );
    }
}

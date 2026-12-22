//! Retain the same handles used by scene nodes without creating render entities.
use crate::{
    model,
    texture::{self, Cache, Usage},
};
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Gltf,
    Color,
    Data,
    Panorama,
}

#[derive(Clone, Debug, PartialEq)]
enum Asset {
    Model(Handle<Gltf>),
    Texture(Handle<Image>),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preload {
    pub id: u32,
    src: String,
    kind: Kind,
    #[serde(skip)]
    asset: Option<Asset>,
    #[serde(skip)]
    reported: bool,
}

impl Preload {
    pub fn validate(&self) -> Result<(), String> {
        match self.kind {
            Kind::Gltf => model::Source {
                src: self.src.clone(),
                scene: None,
            }
            .validate(),
            _ => texture::validate(&self.src, self.kind == Kind::Panorama),
        }
    }

    pub fn bind(&mut self, cache: &mut Cache, world: &World) -> Result<(), String> {
        let mut image = |usage| cache.reserve(world, &self.src, usage).map(Asset::Texture);
        self.asset = Some(match self.kind {
            Kind::Gltf => Asset::Model(model::request(world, &self.src)),
            Kind::Color => image(Usage::Color)?,
            Kind::Data => image(Usage::Data)?,
            Kind::Panorama => image(Usage::Panorama)?,
        });
        Ok(())
    }

    pub fn inherit(&mut self, old: &Self) {
        self.reported = old.reported && self.asset == old.asset;
    }

    pub fn poll(&mut self, world: &World, events: &mut Vec<Value>) -> bool {
        if self.reported {
            return false;
        }
        let result = match self.asset.as_ref().expect("bound preload") {
            Asset::Model(handle) => model::ready(world, handle, &self.src),
            Asset::Texture(handle) => texture::ready(world, handle, &self.src),
        };
        events.push(match result {
            Ok(false) => return true,
            Ok(true) => json!({"id":self.id, "state":"ready"}),
            Err(error) => json!({"id":self.id, "state":"error", "error":error}),
        });
        self.reported = true;
        false
    }
}

//! Project labels after Bevy propagates the camera and all parent transforms.
use crate::{graph::Graph, picking::Request};
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct Anchor {
    id: u32,
    parent: Option<u32>,
    position: [f32; 3],
    occlude: bool,
}

impl Graph {
    pub fn project(&self, world: &mut World, points: &[Anchor], scale: f32) -> Option<Value> {
        let camera = world.get::<Camera>(self.camera)?;
        let pose = *world.get::<GlobalTransform>(self.camera)?;
        let size = camera.physical_viewport_size()?.as_vec2() / scale;
        let logical = camera.logical_viewport_size()?;
        let matrix = camera.clip_from_view() * pose.to_matrix().inverse();
        let inverse = matrix.inverse();
        if !inverse.is_finite() || size.min_element() <= 0. {
            return None;
        }
        let mut labels = serde_json::Map::new();
        for point in points {
            let Some(entity) = point
                .parent
                .map_or(Some(self.root), |id| self.groups.get(&id).copied())
            else {
                continue;
            };
            let Some(parent) = world.get::<GlobalTransform>(entity) else {
                continue;
            };
            let position = parent.transform_point(point.position.into());
            let Ok(view) = world
                .get::<Camera>(self.camera)?
                .world_to_viewport(&pose, position)
            else {
                continue;
            };
            let xy = view / logical * size;
            if xy.min_element() < 0. || xy.cmpge(size).any() {
                continue;
            }
            let distance = position.distance(pose.translation());
            if point.occlude
                && self
                    .pick(
                        world,
                        &Request {
                            seq: 0,
                            x: xy.x,
                            y: xy.y,
                        },
                        scale,
                    )
                    .is_some_and(|h| h.distance + 0.002 < distance)
            {
                continue;
            }
            labels.insert(point.id.to_string(), json!([xy.x, xy.y, distance]));
        }
        Some(
            json!({"size":size.to_array(),"matrix":matrix.to_cols_array(),"inverse":inverse.to_cols_array(),"labels":labels}),
        )
    }
}

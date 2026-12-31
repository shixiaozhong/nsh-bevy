//! NSH native module for the Bevy 3D canvas (DX12, Metal, and WebGPU).
use nsh_core::prelude::*;
use nsh_gpu::GpuRegistry;

mod animation;
mod bvh;
mod camera;
mod device;
mod effects;
mod environment;
pub mod extensions;
mod geometry;
mod graph;
mod instances;
mod material;
mod model;
mod nodes;
mod picking;
mod preload;
mod projection;
mod renderer;
mod section;
mod shaders;
mod simulation;
mod stats;
mod texture;
mod tween;

#[native_module("nsh-bevy-native")]
fn native(registry: &mut Registry) {
    registry.gpu_renderer("bevy.scene", renderer::Scene::default);
}

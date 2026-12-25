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

#[cfg(target_arch = "wasm32")]
mod web_random {
    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

    #[wasm_bindgen]
    unsafe extern "C" {
        #[wasm_bindgen(js_namespace = ["globalThis", "crypto"], js_name = getRandomValues, catch)]
        fn get_random_values(buf: &mut [u8]) -> Result<(), JsValue>;
    }

    // NSH builds wasm32 runtimes with `--cfg getrandom_backend="custom"`.
    #[unsafe(no_mangle)]
    unsafe extern "Rust" fn __getrandom_v03_custom(
        dest: *mut u8,
        len: usize,
    ) -> Result<(), getrandom::Error> {
        if len == 0 {
            return Ok(());
        }
        // SAFETY: caller guarantees `dest` is valid for `len` writable bytes.
        let buf = unsafe {
            std::ptr::write_bytes(dest, 0, len);
            std::slice::from_raw_parts_mut(dest, len)
        };
        for chunk in buf.chunks_mut(65_536) {
            if get_random_values(chunk).is_err() {
                return Err(getrandom::Error::UNEXPECTED);
            }
        }
        Ok(())
    }
}

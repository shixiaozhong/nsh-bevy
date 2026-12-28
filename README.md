# nsh-bevy

Hybrid 3D scene components for [Native Shell (NSH)](https://github.com/longbridge/nsh) backed by Bevy. Declare cameras, lights, PBR materials, glTF models, physics, particles, and custom shaders in TSX while Bevy renders directly into NSH's `gpuView`. The library never creates windows or calls `mount`; your host application owns layout and UI.

## Quick Start

Requires NSH CLI `0.11.1`, Rust toolchain, and Bevy `0.20.1` (locked in `Cargo.lock`).
- **Windows (DX12)**: MSVC + Visual Studio C++ Build Tools (with Windows SDK)
- **macOS (Metal)**: Xcode Command Line Tools
- **Web (WebGPU / `wasm32`)**: `rustup target add wasm32-unknown-unknown`, `clang`, `llvm-ar`, and `wasm-bindgen-cli` matching the `wasm-bindgen` version in the application's generated `.nsh/rust/Cargo.lock`. Set `NSH_WASM_BINDGEN` to the matching executable if your global CLI differs.

Install from your **application directory** using GitHub (resolves the latest release tag automatically), or link a local checkout during development:

```bash
nsh add github:shixiaozhong/nsh-bevy
# Or pin a version range / local path:
# nsh add github:shixiaozhong/nsh-bevy@^0.1
# nsh add --path /path/to/nsh-bevy
```

Mount `Canvas3D` inside a sized container such as `<View class="flex-1">`:

```tsx
import { Box, Camera3D, Canvas3D, DirectionalLight, Sphere } from "nsh-bevy";

export function Scene() {
  return (
    <Canvas3D speed={0.62} onFault={(message) => console.error(message)}>
      <Camera3D position={[4, 3, 7]} />
      <DirectionalLight position={[2, 6, 4]} illuminance={3100} />
      <Box position={[-1, 0, 0]} size={[1.4, 1.4, 1.4]} color="#419FFF" />
      <Sphere position={[1, 0, 0]} radius={0.8} color="#FF7429" />
    </Canvas3D>
  );
}
```

Then run `nsh check` and `nsh run --target macos` (or `--target windows` / `--target web`). No manual TSX copying, host Rust boilerplate, or separate `nsh-bevy-native` import is required.

## App Studio & Playground

Run `.\dev.ps1 run` (Windows) or `./dev.sh run` (macOS / POSIX) from the repository root to launch the **Scene Playground**, then open **App Studio** to explore Digital Twin, Transform Editor, Assembly Inspect, Quality, LOD & Budget, Archive, Runtime, Extensions, and Simulation. See the [App Studio Guide](docs/studio.md).

## Verification & Local Distribution

Run `.\dev.ps1 verify` (Windows) or `./dev.sh verify` (macOS / POSIX) to run `nsh check`, TypeScript public API checks, `cargo fmt`, Clippy, Rust feature-matrix tests, DX12 recovery (Windows), all 18 Playground UI suites, and screenshot pixel-sampling checks.

To export a self-contained local source archive from Git `HEAD` and run a fresh consumer smoke test:
- **Windows**: `.\distribute.ps1 -SmokeTest` (supports `-Target windows|web`)
- **macOS / POSIX**: `./distribute.sh --smoke-test` (supports `--target macos|web`)

See [Compatibility & Local Distribution](docs/distribution.md) for details and optional Cargo feature trimming (`physics`, `particles`, `text3d`).

## Feature Highlights

### Simulation, Particles, 3D Text & Scene Inspector
Open **App Studio → Simulation** to run rigid-body physics (`Physics`, `RigidBody`), GPU particles (`ParticleEmitter`), extruded 3D text (`Text3D`), and live scene inspection (`onInspect`). Open **Lighting & Animation** to seek glTF clips (`time`) and cross-fade (`fadeMs`).
- [Physics, Particles, and 3D Text API](docs/api.md#physics-particles-and-3d-text)
- [Simulation.tsx](examples/playground/src/Simulation.tsx) · [Simulation.test.tsx](examples/playground/Simulation.test.tsx)

### Extensions, Custom Shaders & Secondary Cameras
Open **App Studio → Extensions** to toggle `ShaderMaterial` (`bands`), `NativeComponent` (`turntable`), live `RenderTexture` feeds, full-screen `PostProcess` (`duotone`), and canvas rebuild recovery.
- [Extensions and Custom Materials API](docs/api.md#extensions-and-custom-materials) · [Native Plugin Integration](docs/extensions.md)
- [Extensions.tsx](examples/playground/src/Extensions.tsx) · [src/shaders.rs](src/shaders.rs)

### Asset Preloading & Sparse Instance Updates
Run `nsh run fixtures/Resources.tsx --target macos` (or `windows` / `web`) inside `examples/playground` to test `useGLTF`, `useTexture`, custom `Instances.geometry`, and sparse `updates`.
- [Asset Preloading and Instance Updates API](docs/api.md#asset-preloading-and-instance-updates)
- [fixtures/Resources.tsx](examples/playground/fixtures/Resources.tsx)

### Camera Projections, Pointer Capture & Raycasting
Open **App Studio → Transform Editor** to switch Perspective, Orthographic, and Front views, drag parts along the view plane, or nudge with gizmos.
- [Camera, Pointer Events, and Raycasting API](docs/api.md#camera-pointer-events-and-raycasting)
- [Editor.tsx](examples/playground/src/Editor.tsx) · [fixtures/Navigation.tsx](examples/playground/fixtures/Navigation.tsx)

### Scene Runtime & Native Tweens
Open **App Studio → Runtime** to drive per-frame rotation via `useFrame` and native Bevy easing via `animateTo` alongside `createObjectRef` and `useScene`.
- [Scene Runtime API](docs/api.md#scene-runtime) · [RuntimeLab.tsx](examples/playground/src/RuntimeLab.tsx)

### Custom Meshes, 3D Lines & PBR Textures
Open **Material Workshop** to compare woven PBR maps, copper, blue glaze, HDR `EnvironmentMap` lighting/skybox, emissive maps, and pickable `Line` paths. Regenerate bundled sample maps from the repo root with `cargo run --locked --example make_maps`.
- [Custom Geometry and Textures API](docs/api.md#custom-geometry-and-textures) · [Workshop.tsx](examples/playground/src/Workshop.tsx)

### Dual Canvas & Renderer Recovery
Open **Dual Canvas** to run two independent `Canvas3D` views of the same glTF assembly side by side, testing `onRendererState` and explicit `recover` rebuilds. On Windows, run `cargo test --locked dx12_recovery -- --ignored` for isolated offscreen DX12 device-swap testing.
- [Multi-Canvas and Renderer Recovery API](docs/api.md#multi-canvas-and-renderer-recovery)

### Performance Monitoring & Benchmarks
Open **Performance Lab** to test 1K / 10K / 50K instances, delta material updates, BVH CPU picking, and 30-frame benchmarks. Run `.\dev.ps1 bench` or `./dev.sh bench` for repeatable CPU and UI benchmarks.
- [Performance Monitoring and Benchmarks API](docs/api.md#performance-monitoring-and-benchmarks)

### Batched Instances
Render up to 50,000 instances with shared geometry and per-member `instanceIndex` picking:

```tsx
import { Canvas3D, Instances, type Vec3 } from "nsh-bevy";

const samples: Vec3[] = Array.from({ length: 10000 }, (_, i) => [
  ((i % 100) - 50) * 0.06,
  0,
  (Math.floor(i / 100) - 50) * 0.06,
]);

export function ArrayScene() {
  return (
    <Canvas3D onRendered={(f) => console.log(f.instanceCount, f.batchCount)}>
      <Instances
        id="sensors"
        positions={samples}
        size={[0.05, 0.05, 0.05]}
        color="#39BDFF"
        onClick={(e) => console.log(e.id, e.instanceIndex)}
      />
    </Canvas3D>
  );
}
```

### glTF Models, Node Overrides, Lighting & Animation
Load `.glb` / `.gltf` assets from `assets/` or via NSH `?url` static imports (`asset:/` URIs for desktop and WebGPU), inspect node hierarchies on `onLoad`, override visibility/transforms/materials per part with `ModelNode`, and drive clips with `animation`:

```tsx
import { signal } from "nsh";
import {
  AmbientLight, Axes, Canvas3D, createCameraController, DirectionalLight,
  GLTFModel, Grid, Ground, ModelNode, OrbitControls,
} from "nsh-bevy";

export function PumpViewer() {
  const camera = createCameraController();
  const selected = signal("");
  return (
    <Canvas3D camera={camera} onPointerMissed={() => { selected.set(""); camera.reset(); }}>
      <OrbitControls minDistance={0.25} maxDistance={35} />
      <AmbientLight brightness={180} />
      <DirectionalLight position={[-4, 6, 3]} shadows />
      <Ground y={-1.29} />
      <Grid y={-1.28} />
      <Axes position={[-3, -1.26, 1.6]} />
      <GLTFModel
        id="pump"
        src="pump.glb"
        onLoad={() => camera.fit()}
        onClick={(e) => {
          selected.set(e.nodeName ?? "");
          camera.focus(e.id, e.nodeName);
        }}
        animation={{ clip: "Disassemble", playing: true, loop: true, speed: 1 }}
      >
        <ModelNode name="Motor" highlighted={selected() === "Motor"} />
        <ModelNode name="Outlet" highlighted={selected() === "Outlet"} />
      </GLTFModel>
    </Canvas3D>
  );
}
```

To regenerate the bundled `examples/playground/assets/pump.glb` asset, edit and run `examples/playground/scripts/generate-pump.py` with Python 3.

## Development Commands

From the repository root (Windows uses `.\dev.ps1`, macOS / POSIX uses `./dev.sh`):

```bash
./dev.sh check
./dev.sh test
./dev.sh run
```

Rust unit tests can be run directly with `cargo test --locked`, and public TypeScript contract tests in [tests/public-api.ts](tests/public-api.ts) run with `tsc -p tsconfig.json --noEmit`.

## Package Structure & Scope

- `Cargo.toml` defines package metadata, optional features (`physics`, `particles`, `text3d`), and locked Bevy/NSH dependencies; `nsh.json` maps `nsh-bevy` to `src/index.tsx`.
- `src/index.tsx` exports public TSX components and TypeScript types; `src/lib.rs` registers the `bevy.scene` native GPU view.
- Core Rust modules: `device.rs`, `renderer.rs`, `graph.rs`, `model.rs`, `animation.rs`, `environment.rs`, `instances.rs`, `nodes.rs`, `camera.rs`, `geometry.rs`, `texture.rs`, `material.rs`, `picking.rs`, `section.rs`, `effects.rs`, `extensions.rs`, `shaders.rs`, `simulation.rs`, `preload.rs`, `stats.rs`, `tween.rs`.
- Documentation: [Public API](docs/api.md) · [Architecture & Scene Sync](docs/architecture.md) · [App Studio Guide](docs/studio.md) · [Native Plugins](docs/extensions.md) · [Compatibility & Distribution](docs/distribution.md) · [Playground Design](examples/playground/DESIGN.md)

Verified on Windows DX12, macOS Metal, and Chrome WebGPU (`wasm32`) for single-canvas and dual-canvas scenes (loading relative `assets/` paths and `?url`-imported `asset:/` URIs). Linux, mobile, multi-window hosts, and automatic recovery after real GPU driver resets are not yet verified.

## License

Licensed under the [MIT License](LICENSE).

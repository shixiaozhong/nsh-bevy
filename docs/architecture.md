# Rendering and Scene Synchronization

Before adding or refactoring low-level functionality, follow the Bevy reuse and selection guidelines in [AGENTS.md](../AGENTS.md).

## Scene Runtime

Each `Canvas3D` maintains isolated object handles and frame subscriptions in its TSX context. Runtime writes merge into each node's `local` fields, reusing existing incremental revisions, acknowledgments, and snapshot replay. Handles release on unmount, and reusing a business ID never inherits runtime state from a previous mount. NSH's `requestAnimationFrame` drives frame callbacks, and `batch` coalesces transforms written in the same tick.

Native tweens use Bevy's `bevy_curve` feature, `EaseFunction`, and `Animatable` to interpolate `Transform`. `Tween` attaches to the logical node's root entity, ticks in `Update`, and lets Bevy propagate `GlobalTransform`. Resending the same target does not reset the start pose. On-demand rendering stays awake during active tweens and removes the component on completion. Snapshots store target transforms only; JS never polls entities per frame.

## Public Components

Import from `nsh-bevy`. Logical 3D nodes must mount inside a `Canvas3D`. Scenes use a right-handed Y-up coordinate system with default camera and directional light facing the origin. Cameras and lights use world coordinates and do not inherit `Group` transforms.

| Component | Props & Defaults |
| --- | --- |
| `Canvas3D` | `class` defaults to `flex-1`. `speed` rotates the whole scene around Y in rad/s (`-10..=10`, default `0`). Changing `reset` zeroes rotation and resets the camera. |
| `Camera3D` | `position` triple, defaulting to `[4.7, 3.7, 7]`. Must not be collinear with the Y axis. |
| `DirectionalLight` | `position` triple; `illuminance` in lux (`0..=100000`). Defaults to a `3100` lux key light when omitted. |
| `Box` | Optional `color` / `material`, `position` defaulting to origin, `size` defaulting to `[1, 1, 1]`. |
| `Sphere` | Optional `color` / `material`, `position` defaulting to origin, `radius` defaulting to `0.5`. |
| `Mesh`, `Line` | Custom triangle meshes and pickable 3D tubes. See [Custom Geometry and Textures](api.md#custom-geometry-and-textures). |
| `EnvironmentMap` | Canvas-unique equirectangular IBL panorama; displays skybox background when `brightness > 0`. |
| `StandardMaterial` | Material for `Box`, `Sphere`, `Mesh`, `Instances`, or `ModelNode`. `color` inherits geometry color or white; `emissive` defaults to black (or white with `emissiveMap`). `metalness`, `roughness`, `opacity` in `0..=1` (defaults `0`, `0.55`, `1`). |
| `Group` | Transform container; composes hierarchically up to 32 levels deep. |
| `OrbitControls` | One per canvas; `enabled` defaults to `true`, `target` to origin, `minDistance` / `maxDistance` to `0.25` / `200` (valid `0.01..=10000`). |
| `GLTFModel` | `src` is a relative path in `assets/` or `asset:/` URI; optional 0-based `scene` index (defaults to default or first scene). Supports `onLoad` and `onError`. |
| `ModelNode` | Overrides `visible`, `highlighted`, `position`, `rotation`, `scale`, `material`, and `clip` by node `name` inside a `GLTFModel`. |

`Group`, `Box`, `Sphere`, `Mesh`, `Line`, `Instances`, and `GLTFModel` default `position` to origin, `rotation` to XYZ Euler radians, and `scale` to a uniform number or triple (`|scale|` in `0.001..=1000`). Local transforms apply scale → rotate → translate along Bevy's `ChildOf` hierarchy. Nodes receive stable internal IDs on mount, with parents registered before children. Camera and directional light sit outside the rotating scene root.

Colors use `#RRGGBB`. Up to 1 camera, 1 directional light, and 1,024 spatial nodes are allowed per canvas. Direction vector lengths must be in `0.1..=1000`, and geometry dimensions in `0.001..=1000`.

`onRendered({ width, height, backend, count })` signals that Bevy processed the scene/resize (not a GPU completion fence). Invalid payloads emit `onFault(message)` while preserving the last valid scene. Incrementing `recover` rebuilds the canvas when the device is still valid.

## Stage 6 · Batched Instances and Update Cost

`Instances` can mount inside `Group`s with shared transforms, colors, materials, and pointer callbacks. `positions` holds local-space triples (empty allowed; up to 50,000 total batched instances per canvas). `shape` is `"box"` (default) or `"sphere"`, scaled by `size` (default `[1, 1, 1]`). Members reuse entities by array index.

Each batch uses one TSX logical node, one parent entity, a shared mesh, and a base material. Each position maps to a pickable Bevy child entity so Bevy can batch identical meshes and materials automatically. Updating batch transforms moves only the parent; changing base color updates the shared material handle; resizing preserves the matching prefix. Keep `positions` in a signal or constant and replace the array reference on change—unchanged confirmed references are omitted from delta patches.

Pointer hits report `instanceIndex`, `enter`/`leave` fire at batch boundaries, and `camera.focus(id)` frames the whole batch. `FrameInfo.count` counts solids, glTF instances, and all batched members; `instanceCount` and `batchCount` track `Instances` only.

## Stage 5 · Animation, Lighting, and Helpers

`ModelInfo.animations` lists clips in file order (unnamed clips use `Animation<index>`, and numeric indices disambiguate duplicate names). Pass `animation={{ clip, playing, loop, speed, restart, time, fadeMs }}` to `GLTFModel` (`speed` in `0.01..=16`). Each instance binds its own `AnimationPlayer`, keeping frames active while playing and going idle when paused or finished. Avoid driving animated transform channels simultaneously with `ModelNode`. Verification covers rigid-body glTF animation; skinned/morph picking is not yet verified.

| Component | Parameters & Units |
| --- | --- |
| `AmbientLight` | Global ambient light (one per canvas); `brightness` default `80` (`0..=100000`). |
| `DirectionalLight` | World `position` aimed at origin; `illuminance` in lux; supports `color`, `shadows`. |
| `PointLight` | World `position`; `intensity` default `15000` lm; `range` default `20`. |
| `SpotLight` | Same as `PointLight` plus `target` (default origin) and outer half-angle `angle` in radians (default `0.6`, `0.01..=1.56`). |
| `Ground` | Horizontal shadow-receiving plane; `size` default `10`, `y` default `0`. |
| `Grid` | Horizontal reference grid; `size` default `10`, `divisions` default `20` (`1..=256`), `y` default `0.005`. |
| `Axes` | Origin axes (`size` default `1`, RGB = +X/+Y/+Z). |

Local lights (point + spot) cap at 16 combined, with a 12-face shadow-map budget (point lights use 6 faces, spotlights use 1). Lights and helpers use world coordinates and are excluded from picking, framing, and object counts.

## Stage 4 · Model Instances and Camera

- `GLTFModel.onLoad(info)` fires once the instance is ready, reporting `id`, `src`, `scene`, `nodes` (`name`, `parent`, `meshCount`, original local transform), and `animations`. Changing outer transforms or `ModelNode` overrides does not re-fire `onLoad`. Load errors emit `onError(message)` and `onFault`; validation errors emit `onFault`.
- `ModelNode.name` matches case-sensitively across all identically named nodes in the instance (one `ModelNode` per name; missing names report `onFault`). Visibility, material, and amber highlight inherit down the hierarchy (`highlighted={false}` clears inherited highlight). Removing overrides restores imported transforms and original material handles without mutating materials shared with other instances.
- Each canvas binds one `createCameraController()` for `focus(id, nodeName?)`, `fit()`, and `reset()`. Framing computes distance once from visible world bounds, projection FOV/height, and viewport aspect ratio while preserving viewing direction and respecting `OrbitControls` limits.

## Picking and Pointer Events

Viewport queries use Bevy's `Camera::viewport_to_world`; orthographic views use `OrthographicProjection` with `ScalingMode::FixedVertical`. Camera transitions reuse `Tween`, while projection switches swap `Projection` directly. Orthographic occlusion compares depth along the camera forward axis.

Public raycasts and pointer gestures share a sequenced request queue that survives prop coalescing. Native code resolves batches after `GlobalTransform` propagation using `bevy_picking`'s `ray_mesh_intersection` (double-sided) pre-filtered by world bounding boxes via `RayCast3d`. Meshes with tiny triangles that fall below Bevy 0.20's fixed determinant tolerance are tracked via `AssetEvent<Mesh>` and tested in normalized local space against regular hits. Triangle strips are queried across all three winding offsets without copying indices. Only CPU-readable static triangles are tested.

- `onClick` and `onPointerMove` bubble from leaf to parent `Group`s; `onPointerEnter` / `onPointerLeave` fire only for newly entered or exited path segments. `stopPropagation()` stops the current event. Background clicks trigger `Canvas3D.onPointerMissed()`.
- Moving past 4 logical points suppresses clicks; pointer capture holds until mouse release even when NSH's press gesture ends early.

## Materials

`StandardMaterial` children or `material` props set PBR parameters (`material.color` takes precedence over geometry `color`). `alphaCutoff` selects `AlphaMode::Mask`; otherwise `opacity < 1` selects `AlphaMode::Blend`. Semi-transparent meshes remain pickable; fully transparent (`opacity === 0`) materials do not block picking behind them.

## Division of Responsibilities

1. TSX components register lazy readers in NSH Context with stable numeric IDs per mount and per-node dependency caching. The first frame sends a full snapshot; subsequent commits send delta patches against the last acknowledged revision.
2. Rust merges patches and validates the entire candidate scene before mutating ECS. `Graph` diffs by ID, reusing entities, meshes, and material handles while despawning removed nodes. Unit cube and sphere meshes are shared per canvas.
3. `GpuRenderer::prepare` uses NSH 0.11.0's `Device`, `Queue`, `Adapter`, and `Instance` directly, caching them per device for rebuilds and falling back to adapter enumeration only when unavailable (e.g., offline DX12 recovery tests).
4. Bevy initializes without windows or pipelined rendering, retaining SubApps driven by NSH's render thread. Frame compute threads are capped at 1 worker to minimize scheduling overhead while NSH waits for frame submission; I/O and async compute pools keep defaults. Every frame rebinds NSH's live `TextureView` and format before calling `update`.
5. Scene rotation uses NSH frame delta clamped to 100 ms. Static canvases draw up to 4 initial warmup frames for camera/PBR pipeline preparation, 1 frame per subsequent scene/resize change, and at least 5 frames after object counts drop to flush asset reclamation. On-demand rendering stops requesting frames once idle.

## Orbit and Async Assets

- Drag and wheel inputs send orbit deltas through a dedicated `orbit` prop (pitch clamped to `±1.56` rad) without re-sending scene nodes.
- Models reuse handles when `src` and `scene` match, disabling embedded glTF cameras/lights and keeping frames active until `WorldInstance` is ready.
- Only trusted local paths inside `assets/` or NSH `asset:/` URIs (via `?url` static imports) are accepted; absolute paths, `..`, and fragments are rejected. Desktop reads from `assets/`; WebGPU uses Bevy's `HttpWasmAssetReader` against `/assets/`. Async failures do not roll back already-applied scene changes; recover by switching `src` or unmounting the failed node.

## Compatibility

Pinned to NSH `0.11.0`, Bevy `0.20.1`, and shared `wgpu 30`. Do not upgrade independently to a Bevy branch requiring `wgpu 31`.

NSH `0.11.0` exposes raw `GpuContext::adapter()` and `GpuContext::instance()` (see [longbridge/nsh#7162](https://github.com/longbridge/nsh/issues/7162)), which `renderer.rs` uses directly with enumeration fallback only when absent.

## Stage 8 · Delta Updates, BVH Picking, and Reclamation

- Each canvas tracks its own sequence revision and mount keys. Unacknowledged revisions fall back to full snapshots; stale bases, duplicate keys, out-of-range values, and invalid parent links reject atomically before mutating ECS.
- `Instances` retains confirmed position arrays in shared read-only slices (`Arc`) so material-only updates skip re-validating positions.
- Each batch builds a local-space BVH. Interactive batches of ≥ 1,000 members pre-build asynchronously on `AsyncComputeTaskPool` using weak references; smaller batches build on demand. Batch transforms and recolors preserve the BVH.
- Unmounting frees private materials and child entities while keeping shared unit meshes for the canvas lifetime. GPU timing uses async readback with at most one sample in flight.

## Stage 9 · Device Sharing and Recovery Boundaries

Multiple `gpuView` canvases in one window share NSH's `Device` and `Queue` while owning independent SubApps, `Graph`, snapshots, controllers, BVHs, and timers.

Because Bevy's `RenderPlugin::finish` installs device-wide error callbacks, `device.rs` reinstalls a unified per-device callback after each canvas init: synchronous errors attribute via thread-local submission scope, and device-lost notifications wake all live canvases via weak references (reporting each fault once). On Windows DX12, HAL device identity checks distinguish recreated devices even if wgpu IDs repeat, triggering world teardown and scene snapshot replay without re-sending CPU-retained coordinate buffers from TSX.

## Stage 10 · Custom Geometry and Texture Sync

- `geometry.rs` converts custom triangles and polyline paths into indexed meshes (sweeping an octagonal tube via parallel transport with end caps for `Line`). Confirmed geometry arrays compare by reference in TSX and reuse `Arc` buffers in Rust.
- `texture.rs` loads textures asynchronously via `AssetServer::add_async` on Bevy's I/O pool, caching handles by `(path, usage)` (`color`, `data`, `panorama`) with path validation, size caps, and decode memory budgets.
- Equirectangular panoramas resample bilinearly into 6-face `RGBA16F` cubemaps (`64..=512` per face), feeding Bevy's `GeneratedEnvironmentMapLight` and `Skybox`.
- Scene commits wait for active material/environment textures to load before applying ECS changes and acknowledging revisions.

## Stage 15 · Ecosystem Components

- [simulation.rs](../src/simulation.rs) registers physics and particle adapters in the native component table. Enabling simulation on an already-running plain canvas triggers one world rebuild via the existing recovery flow because Bevy closes plugin registration after `App::finish`; subsequent additions/removals do not rebuild.
- `physics` (`bevy_rapier3d`), `particles` (`bevy_sprinkles`), and `text3d` (`meshtext` + `bevy/bevy_text` + `bevy/default_font`) are exposed as optional Cargo features enabled by default. Disabling unused features trims dependencies and compile time while returning clear validation errors at scene parse time without affecting `onInspect` or core rendering.
- Rapier `0.37` syncs rigid bodies, colliders, and velocities in `PostUpdate` (`max_dt = 1/30`, `substeps = 2`), keeping simulated poses separate from declared transforms. Sprinkles `0.4` drives GPU compute/instanced particles with `Finished` observers and per-canvas `GradientTextureCache`. (`bevy_hanabi 0.20` triggered DXC shader errors on DX12 `zero_buffer` and was excluded.)
- [animation.rs](../src/animation.rs) builds an `AnimationGraph` per model instance with `AnimationTransitions` and `ActiveAnimation`, preserving `ModelNode` overrides and device replay.
- [geometry.rs](../src/geometry.rs) extrudes glyphs from Bevy's built-in font via `meshtext`, reusing Bevy `Mesh` normals, AABBs, materials, picking, and vertex budgets.
- `onInspect` queries only entities tagged with `Target` and emits world transforms, visibility, and body states to TSX.

## Stage 14 · Plugins, Custom Materials, and Secondary Cameras

- [extensions.rs](../src/extensions.rs) stores process-wide plugin factories installed before `App::finish` and per-World name catalogs for components, materials, and post-processing.
- Native components attach to `Group` root entities; custom materials attach to solid/mesh entities while preserving base `StandardMaterial` handles; post-processing attaches to the main camera.
- [shaders.rs](../src/shaders.rs) uses Bevy `0.20.1`'s `MaterialPlugin` and `FullscreenMaterialPlugin` with embedded WGSL shaders.
- `RenderTexture` creates an offscreen target via `Image::new_target_texture`, `RenderTarget::Image`, and a `Camera3d` at order `-1`. The main camera sees layers 0 and 1; secondary cameras see layer 0 only while receiver surfaces occupy layer 1 (custom plugins should use layer 2+). Moving a secondary camera reuses the entity and image; resizing replaces the target; removing the surface cleans up both.

## Stage 13 · Asset Preloading and Sparse Instance Updates

- `preload.rs` holds strong Bevy handles per canvas, sharing model/texture loaders and validation without creating scene hierarchies or blocking scene acknowledgments.
- `Instances.geometry` shares one `Mesh` handle per batch and deduplicates per-color material handles.
- Base arrays compare by reference (`Arc`-backed in Rust); sparse `updates` diff changed index unions in place and restore base values when overrides are removed.
- Conservative local BVHs use `MeshAabb` across rotated/scaled bounds; transform-overridden members bypass stale BVH cells and are tested directly against actual mesh geometry.

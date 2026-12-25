# nsh-bevy Public API

NSH applications import declarative 3D TSX components from `nsh-bevy` and mount scene nodes inside a `Canvas3D`. Each component exports a matching `*Props` type. Keep component instances mounted and drive dynamic props with NSH signals.

| Category | Components / Hooks | Related Types |
| --- | --- | --- |
| Canvas & Camera | `Canvas3D`, `Camera3D`, `OrbitControls` | `FrameInfo`, `CameraController`, `Vec3`, `RendererState`, `Benchmark`, `PerformanceStats`, `Raycaster`, `RayInput`, `RayHit` |
| Hierarchy & Events | `Group` | `ObjectProps`, `TransformProps`, `PointerEvent3D` |
| Scene Runtime | `createObjectRef`, `useScene`, `useFrame` | `ObjectRef`, `ObjectHandle`, `SceneRuntime`, `FrameState`, `Transition` |
| Geometry & Materials | `Box`, `Sphere`, `Mesh`, `Line`, `StandardMaterial`, `Instances` | `SolidProps`, `MeshProps`, `MeshData`, `LineProps`, `Vec2`, `InstancesProps`, `InstanceUpdate`, `StandardMaterialProps` |
| Asset Preloading | `useGLTF`, `useTexture` | `AssetResource` |
| Native Extensions | `NativeComponent`, `ShaderMaterial`, `PostProcess`, `RenderTexture` | `NativeComponentProps`, `ShaderMaterialProps`, `PostProcessProps`, `RenderTextureProps` |
| Simulation & 3D Text | `Physics`, `RigidBody`, `ParticleEmitter`, `Text3D` | `PhysicsProps`, `RigidBodyProps`, `ParticleEmitterProps`, `Text3DProps`, `SceneObjectInfo` |
| glTF | `GLTFModel`, `ModelNode` | `ModelInfo`, `ModelNodeInfo`, `AnimationProps` |
| Lighting & IBL | `AmbientLight`, `DirectionalLight`, `PointLight`, `SpotLight`, `EnvironmentMap` | Positions use `Vec3`; colors use `#RRGGBB` |
| Helpers | `Ground`, `Grid`, `Axes` | World coordinates, Y-up |
| Overlays & Measures | `Html3D`, `Label3D`, `Marker3D`, `DistanceMeasure`, `AngleMeasure` | `Html3DProps`, `Label3DProps`, `Marker3DProps`, `DistanceMeasureProps`, `AngleMeasureProps` |
| Editing, Clipping, Quality | `TransformControls`, `ModelNode`, `Camera3D` | `TransformValue`, `TransformMode`, `ClippingPlane`, `CameraEffects` |
| LOD, Budget, Archive | `LOD`, `SceneBudget`, `SceneObjects` | `LODProps`, `SceneBudgetProps`, `SceneDocument`, `SceneObject` |

See the [App Studio Guide](studio.md) for `camera.project` / `camera.unproject`, `adjustTransform`, `importScene`, `exportScene`, `createSceneHistory`, and component constraints.

## Integration Conventions

1. Create a controller once before mount with `createCameraController()` and pass it to `Canvas3D.camera`. Each canvas binds one controller. After mount, call `fit()`, `focus(id, nodeName?)`, and `reset()`.
2. Add `OrbitControls` as needed. Clicking the nearest visible object bubbles pointer events up through parent `Group`s. Give business objects unique string `id`s; batched members also report `instanceIndex` and glTF parts report `nodeName`. Background clicks invoke `Canvas3D.onPointerMissed`.
3. `GLTFModel.src` accepts a relative path inside the host `assets/` directory or an NSH `?url`-imported `asset:/` URI. `onLoad` returns the node hierarchy and animation clip names; target parts by file node name via `ModelNode`. Material overrides apply only to that instance. Models stay static unless `animation` is configured (`playing: false` pauses, incrementing `restart` replays from the start, `loop: false` plays once).
4. `onRendered` reports physical pixel `width` and `height` plus total object `count` (including batched members); `batchCount` and `instanceCount` track `Instances` only. Use `onRendered` for scene/resize confirmation, not FPS measurement. `onFault` reports scene or device errors; `onError` reports model load failures.
5. Internal numeric IDs, bridge payloads, Rust registration internals, and raw `gpuView` props are private. Pass only public props. See [Architecture & Scene Sync](architecture.md) for runtime ranges and defaults.

## Scene Runtime

Call `useScene()` and `useFrame(callback)` inside child components of `Canvas3D`. Each canvas maintains isolated object handles and frame subscriptions.

```tsx
import { Box, Canvas3D, Group, createObjectRef, useFrame, useScene } from "nsh-bevy";

function Fan() {
  const rotor = createObjectRef();
  const scene = useScene();
  useFrame(({ delta }) => rotor.current?.rotateY(2 * delta));
  return (
    <Group id="fan" onClick={() => {
      scene.getObject("fan")?.animateTo({ position: [0, 1, 0] }, { durationMs: 650 });
    }}>
      <Group objectRef={rotor}>
        <Box size={[2, 0.12, 0.25]} />
        <Box size={[0.25, 0.12, 2]} />
      </Group>
    </Group>
  );
}

export function Scene() {
  return <Canvas3D><Fan /></Canvas3D>;
}
```

### Objects and Batched Updates

- Create `createObjectRef()` once per mount and bind via `objectRef` (NSH reserves `ref` for native views). Supported on `Group`, `Box`, `Sphere`, `Mesh`, `Line`, `GLTFModel`, `Instances`, and `Marker3D`. For models and instance batches, the ref targets the root entity.
- `ref.current` is `null` before mount and after unmount. One ref cannot bind to multiple nodes simultaneously. Calling methods on a stale handle after unmount throws; re-read `current` after remounting.
- `scene.getObject(id)` returns the first matching mounted handle in the current canvas, or `undefined`. Use unique IDs. Refs and lookups reflect TSX mount state rather than async model load completion.
- `getTransform()` returns the local target `position`, `rotation`, and `scale` triples (not GPU state or mid-tween poses). `setTransform(patch)` overrides supplied fields, `rotateY(radians)` increments the local XYZ Euler Y component, and `reset()` clears overrides to restore declared props.
- `scene.batch(() => { ... })` uses NSH synchronous batching so later reads in the same batch observe earlier writes. Each frame-callback tick is already batched. Pass fresh arrays instead of mutating returned vectors in place.

### Frame Subscriptions and Native Tweens

- `useFrame(({ delta, elapsed, scene }) => { ... })` returns a stop function and cleans up automatically on unmount. Each canvas shares one NSH display-frame clock in seconds (`delta` is `0` on the first tick, resetting when the last listener stops). Active subscriptions request animation frames; on-demand canvases only redraw when scene state changes. Callbacks do not represent GPU completion.
- `animateTo(patch, { durationMs, easing })` accepts integer milliseconds in `1..=60000`, defaulting to `"cubicInOut"` (or `"linear"`). Bevy interpolates local transforms natively with quaternion slerp for rotations. Use `rotateY` for continuous full turns.
- Each object holds one active transform target. Retargeting mid-tween starts from the displayed pose; direct writes or `reset()` cancel active tweens. Nest `Group`s to run independent motions. Sign-crossing scales, remounts, and canvas rebuilds apply target transforms directly without passing through zero scale or replaying stale tweens.

## Camera, Pointer Events, and Raycasting

Create `const camera = createCameraController()` once during component setup and bind it to `Canvas3D`. Camera state, orbit controls, and render targets are isolated per canvas.

```tsx
<Canvas3D camera={camera}>
  <Camera3D position={[0, 0, 6]} projection="orthographic" height={5}
    near={0.1} far={200} transition={{ durationMs: 420 }} />
  <OrbitControls />
  <Box id="housing" onDoubleClick={e => camera.focus(e.id)} />
</Canvas3D>
```

| `Camera3D` Prop | Convention |
| --- | --- |
| `projection` | Defaults to `"perspective"`. `"orthographic"` fixes vertical span and adjusts horizontal span by aspect ratio |
| `fov` | Perspective vertical field of view in radians; defaults to `π/4`, range `[0.001, π)` |
| `height` | Initial orthographic vertical span in world units; defaults to `6`, range `0.001..=100000` |
| `near`, `far` | Perspective defaults to `0.1` / `1000`; orthographic defaults to `0` / `1000`. `near < far`, non-negative (`> 0` for perspective) |
| `transition` | Initial pose applies immediately; subsequent position or framing changes ease with the same duration/easing options as `animateTo`. Projection changes and orbit drags apply directly |

### Raycasting

`useScene()` and `CameraController` expose identical async raycast methods. Screen queries use logical canvas coordinates from the top-left (matching `camera.project(point)`). World ray directions need not be normalized, but must be non-zero.

```ts
const first = await camera.raycast([120, 80]);
const hits = await camera.raycastAll({ origin: [0, 0, 8], direction: [0, 0, -1] });
```

- `raycast` returns the nearest `RayHit` or `null`; `raycastAll` returns the nearest hit per intersected mesh sorted front-to-back (or `[]`). Multiple primitives inside one glTF instance may share the same business `id`. World rays can hit objects outside the viewport.
- Each hit contains `id`, world `position`, world triangle `normal`, `distance` (from camera or ray `origin`), and optional `uv`, `nodeName`, and `instanceIndex`. `uv` may be absent on meshes without UVs or via the tiny-triangle fallback path. Picking always tests static CPU triangle geometry.
- Each canvas allows at most 128 concurrent pending queries (including internal gesture queries). Overflow, invalid inputs, canvas unmount, or renderer errors reject pending promises. Handle rejections and avoid unbounded per-frame queuing.

### Pointer and Drag Events

- `onPointerDown` and `onPointerUp` map to the primary desktop button; `onDoubleClick` follows NSH click counts (the second click also fires `onClick`). Right-click triggers `onContextMenu`. `onWheel` provides `wheelDelta` and `wheelMode`; calling `stopPropagation()` prevents `OrbitControls` from zooming on that event.
- Calling `e.setPointerCapture()` inside `onPointerDown` routes subsequent moves and release to that node until `e.releasePointerCapture()`, primary release, or node unmount.
- Registering `onDragStart`, `onDrag`, or `onDragEnd` captures automatically. Moving past 4 logical points starts dragging, suppressing clicks and camera orbit. During capture, `position` stays at the initial hit point, `screen` tracks logical coordinates, and `dragDelta` reports cumulative world displacement parallel to the initial view plane. Convert into parent space when applying inside transformed parents.

## Physics, Particles, and 3D Text

```tsx
<Canvas3D onInspect={items => objects.set(items)}>
  <Camera3D position={[0, 0, 7]} />
  <Text3D id="title" text="NSH" position={[0, 2, 0]} height={0.65} depth={0.18} />
  <Physics gravity={[0, -9.81, 0]} paused={paused()}>
    <RigidBody id="ball" position={[0, 1, 0]} radius={0.45} reset={reset()}>
      <Sphere radius={0.45} color="#F5A14C" />
    </RigidBody>
    <RigidBody type="fixed" position={[0, -1, 0]} size={[5, 0.2, 2]}>
      <Box size={[5, 0.2, 2]} />
    </RigidBody>
  </Physics>
  <ParticleEmitter position={[1, 0, 0]} count={240} lifetime={1.2} loop color="#60F6CD" />
</Canvas3D>
```

- Each canvas shares one physics world. At most one optional `Physics` component is allowed (default gravity `[0, -9.81, 0]`). `paused` affects rigid bodies only. Sleeping bodies allow on-demand rendering to go idle. Use meters, seconds, and radians, keep parent frames static, and avoid pairing tweens with rigid bodies.
- `RigidBody` defaults to dynamic (`type="fixed"` makes it static). Colliders are independent of child meshes, defaulting to a unit box (`size` gives full box extents; setting `radius` switches to a sphere; range `0.001..=1000`). Initial `velocity` and `angularVelocity` default to zero (component magnitudes ≤ `1000`). `restitution` is `0..=1` (default `0`), `friction` is `0..=10` (default `0.5`). Changing body parameters or incrementing `reset` restores the declared pose and velocity; unrelated scene updates preserve live motion.
- `ParticleEmitter` emits 256 particles in a single burst by default. `loop` spreads emission continuously over each `lifetime`; changing `restart` replays bursts. At most 16 emitters per canvas: `count` `1..=8192`, `lifetime` `0.05..=60` s (default `1`), `speed` `0..=1000` (default `1`), spherical `radius` `0.001..=1000` (default `0.1`), billboard `size` `0.001..=100` (default `0.05`), plus optional `acceleration`, hex `color`, and `seed`. Individual particles do not participate in picking or physics collisions.
- `Text3D` extrudes a centered mesh from Bevy's built-in font with full transform, material color, focus, and picking support (`height` default `1`, `depth` default `0.1`, range `0.001..=100`). Supports single-line glyphs covered by Bevy's built-in font, up to 64 characters and 100,000 vertices, with no texture UVs. Use `Label3D` for multilingual or screen-space labels.
- Mounting the first simulation component on an already-running plain canvas triggers one Bevy world rebuild to register the simulation plugins and replay the latest scene. Mount `Physics` in the initial scene if you want to avoid that one-time rebuild.
- `physics`, `particles`, and `text3d` are optional Cargo features enabled by default; disabling them returns clear validation errors if those components are used.

### Scene Inspection and Animation Seeking

`Canvas3D.onInspect` emits `SceneObjectInfo[]` in registration order with `id`, optional `parent`, `kind`, world `position`, and inherited `visible` state (rigid bodies also include linear `velocity` and `sleeping`). Instance batches and glTF models each emit one entry. Sampling runs roughly every 150 ms while active, sends a final update on idle, and does zero work when unsubscribed. See [Simulation.tsx](../examples/playground/src/Simulation.tsx).

`GLTFModel`'s `animation.time` seeks in seconds whenever `time`, `clip`, or `restart` changes (clamped to clip end). For example, `animation={{ clip: "Disassemble", playing: false, time: 1 }}` inspects the 1-second pose. `fadeMs` cross-fades between playing clips up to `60000` ms (default `0`). Pausing mid-fade holds the target clip's current time and ends the blend.

## Extensions and Custom Materials

Built-in `turntable`, `bands`, and `duotone` extensions are registered via native plugins. Names are case-sensitive. Parameters must be JSON-serializable; pass a fresh object to trigger updates. Invalid names, types, or ranges are reported via `onFault`.

```tsx
import { Box, Canvas3D, NativeComponent, PostProcess, RenderTexture, ShaderMaterial, Sphere } from "nsh-bevy";

function Preview() {
  return (
    <Canvas3D>
      <NativeComponent name="turntable" params={{ angle: 0.4 }}>
        <Sphere radius={0.9}>
          <ShaderMaterial name="bands" uniforms={{ color: "#1B5F89", accent: "#6CF1D1", frequency: 3 }} />
        </Sphere>
        <Box position={[1, 0.4, 0]} size={[0.3, 0.3, 0.3]} color="#FFA450" />
      </NativeComponent>
      <Box position={[2.4, 0, 0]} size={[2, 2, 0.1]}>
        <RenderTexture position={[0, 0.5, 4]} width={512} height={512} />
      </Box>
      <PostProcess name="duotone" uniforms={{ dark: "#21163A", light: "#FFB477", strength: 0.7 }} />
    </Canvas3D>
  );
}
```

| Component | Convention |
| --- | --- |
| `NativeComponent` | Supports `Group` transforms, nesting, refs, and events, plus `name` and optional `params`. Built-in `turntable` accepts local Y `angle` and `speed` in rad/s (default `0`, `|speed| <= 100`). Set `renderMode="always"` for continuous spinning. |
| `ShaderMaterial` | Exclusive material child of `Box`, `Sphere`, or `Mesh`. Built-in `bands` accepts `#RRGGBB` `color` and `accent` plus world-space `frequency` (`0.01..=512`). |
| `PostProcess` | Attaches to the main camera (at most one per canvas). Built-in `duotone` blends `dark` and `light` by luminance with `strength` in `0..=1`. |
| `RenderTexture` | Exclusive material child of `Box`, `Sphere`, or `Mesh`. Secondary camera `position` and `target` (default origin, must differ), `fov` (`0.05..=3` rad, default `π/4`), `background` (default `#101827`), and integer pixel `width` / `height` (`16..=1024`, default `512`). |

`ShaderMaterial` and `RenderTexture` are mutually exclusive with `material` and `StandardMaterial`; unmounting restores the base material. `RenderTexture` requires UVs on custom `Mesh`es and allows at most 4 secondary cameras per canvas. Secondary cameras render layer 0 only (excluding render-texture receiver surfaces on layer 1) to prevent feedback loops. Each screen adds one render pass and is counted separately from file texture budgets. Clicking a screen picks the receiver surface rather than forwarding rays into the secondary camera.

See [Native Plugin Integration](extensions.md) for registering custom Rust extensions.

## Asset Preloading and Instance Updates

Call `useGLTF(src)` or `useTexture(src, usage?)` during initialization inside a `Canvas3D` child. The returned `AssetResource` exposes `src`, reactive `state()` (`"loading"` → `"ready"` | `"error"`), and `error()`. Paths and budgets validate on scene commit via `Canvas3D.onFault`. Remount the calling component to switch paths.

Preloading does not render the model or block interaction. Pass `model.src` to `GLTFModel` or `texture.src` to materials. Texture usage defaults to `"color"`, with `"data"` for linear normal/metallic-roughness maps and `"panorama"` for HDR/IBL maps. Resources are shared per canvas by `(path, usage)` and released on unmount.

Each canvas allows at most 64 preload declarations. Preloaded textures share `SceneBudget.textures` (up to 32 path/usage entries). Preloaded glTFs count toward `PerformanceStats.models`, while mounted `GLTFModel` nodes count toward `SceneBudget.models` and `FrameInfo.count`.

```tsx
import { Instances, type InstanceUpdate, type MeshData, type Vec3 } from "nsh-bevy";

const triangle: MeshData = { positions: [[-0.5, -0.5, 0], [0.5, -0.5, 0], [0, 0.5, 0]] };
const centers: Vec3[] = [[-1, 0, 0], [1, 0, 0]];
const colors = ["#36CDBE", "#5DA9FF"];
const raised: InstanceUpdate[] = [{ index: 1, position: [1, 1, 0], scale: 1.2, color: "#FF853E" }];

function Pair(props: { selected: boolean }) {
  return (
    <Instances geometry={triangle} positions={centers} colors={colors}
      updates={props.selected ? raised : undefined} />
  );
}
```

| `Instances` Prop | Convention |
| --- | --- |
| `positions`, `shape`, `size` | Local-space coordinate triples. Defaults to unit `box` (or `sphere`) with base `size` `[1, 1, 1]`. Up to 50,000 total batched members per canvas. |
| `geometry` | Shared `MeshData` taking precedence over `shape`. Validated identically to `Mesh` (UVs required for textures), counted once toward vertex budget, and scaled by `size`. |
| `rotations`, `scales`, `colors` | Optional arrays matching `positions.length`: XYZ Euler radians, uniform or 3-axis scales (`0.001..=1000`), and `#RRGGBB` base colors. |
| `updates` | Sparse override list with unique in-bounds 0-based `index` values. Omitted fields fall back to base arrays; removing an entry restores that member. |

Component transforms apply to the whole batch, and pointer/ray hits report `instanceIndex`. Replace arrays to signal changes while keeping unchanged array references intact so delta patches skip resending confirmed positions. Sparse `updates` suit small targeted edits; replace base arrays for wholesale reordering.

## Custom Geometry and Textures

The example below uses `assets/weave.png` and `assets/softbox.hdr` (available in [examples/playground/assets](../examples/playground/assets)):

```tsx
import { Camera3D, Canvas3D, EnvironmentMap, Line, Mesh, StandardMaterial } from "nsh-bevy";

export function Surface() {
  return (
    <Canvas3D onFault={message => console.error(message)}>
      <Camera3D position={[0, 0, 5]} />
      <EnvironmentMap src="softbox.hdr" intensity={680} />
      <Mesh id="panel" positions={[[-1,-1,0], [1,-1,0], [0,1,0]]}
        uvs={[[0,1], [1,1], [0.5,0]]} onClick={e => console.log(e.id)}>
        <StandardMaterial map="weave.png" repeat={[2, 2]} clearcoat={0.4} />
      </Mesh>
      <Line id="route" points={[[-1,0,0.1], [0,0.3,0.1], [1,0,0.1]]}
        color="#FF7429" width={0.04} onClick={e => console.log(e.id)} />
    </Canvas3D>
  );
}
```

| Component | Inputs & Limits |
| --- | --- |
| `Mesh` | `positions`: 3–100,000 local `Vec3`s. `indices`: optional 0-based triangle indices up to 300,000 (omitting groups every 3 vertices). Counter-clockwise front faces; degenerate triangles are rejected. |
| `Mesh` | `normals` and `uvs` match `positions.length`. Smooth normals are computed if omitted; duplicate vertices for hard edges or UV seams. `uvs` are required with textures and used to generate tangents. |
| `Line` | `points`: 2–8,192 local `Vec3`s (`>= 3` when `closed` is `true`, without repeating the start point). Adjacent coincident points and 180° fold-backs are rejected. `width` defaults to `0.03` (`0.0001..=1000`), rendered as an unlit octagonal tube with `color` and `opacity`. |
| `EnvironmentMap` | At most one per canvas. `src`: 2:1 equirectangular panorama, at least `64 × 32`. `intensity` defaults to `800`, `brightness` defaults to `0` (IBL only, preserving canvas background); both `0..=100000`. `rotation` turns around Y in radians (default `0`). |

Both `Mesh` and `Line` support `Group`, transforms, and pointer events, each counting as one object. Total custom vertices per canvas are capped at 300,000 (including expanded tube vertices). Coordinate and UV components must stay within `±10000`. Treat geometry arrays as immutable and replace array references to update. Picking tests triangle geometry without alpha-testing texture pixels.

### `StandardMaterial` Maps and Surface Props

Use `material` or a single `StandardMaterial` child on `Box`, `Sphere`, `Mesh`, `Instances`, or `ModelNode`. Overriding an imported glTF material requires matching UVs (and tangents for normal maps) on the source mesh.

| Prop | Description |
| --- | --- |
| `map`, `emissiveMap` | sRGB color and emissive maps multiplied by `color` and `emissive` (`emissive` defaults to white when `emissiveMap` is set). `emissiveIntensity` defaults to `1` (`0..=1000`). |
| `normalMap`, `metallicRoughnessMap` | Linear textures: tangent-space normals, and green=roughness / blue=metalness multipliers (set `metalness` explicitly since it defaults to `0`). |
| `repeat`, `offset` | Shared UV scale-then-offset across all four maps; defaults `[1, 1]` and `[0, 0]` (`|repeat|` in `0.001..=1000`, `|offset| <= 10000`). |
| `reflectance`, `clearcoat`, `clearcoatRoughness` | Dielectric reflectance, clearcoat weight, and clearcoat roughness in `0..=1` (defaults `0.5`, `0`, `0.5`). |
| `alphaCutoff`, `doubleSided`, `unlit` | `alphaCutoff` (`0..=1`) enables alpha masking; otherwise `opacity < 1` enables blending. `doubleSided` and `unlit` default to `false`. |

Texture paths use forward-slash relative paths inside `assets/` or `asset:/` URIs. Supported formats are PNG, JPEG, and (for panoramas) Radiance HDR, up to `4096 × 4096` and 128 MiB decoded budget, with at most 32 `(path, usage)` combinations per canvas. While loading, the previous scene stays visible; errors report via `onFault`. See [Workshop.tsx](../examples/playground/src/Workshop.tsx).

## Multi-Canvas and Renderer Recovery

Multiple `Canvas3D` instances can mount side by side inside one window as long as each receives non-zero layout dimensions, distinct `testID`s, and its own `CameraController`. Object IDs and scene revisions are isolated per canvas. See [Compare.tsx](../examples/playground/src/Compare.tsx).

```tsx
import { signal } from "nsh";
import { Box, Canvas3D, type RendererState } from "nsh-bevy";

export function Preview() {
  const recover = signal(0);
  function status(info: RendererState) {
    console.log(info.generation, info.state, info.message);
  }
  return (
    <Canvas3D recover={recover()} onRendererState={status}
      onFault={message => console.error(message)}>
      <Box id="part" onClick={() => recover.update(n => n + 1)} />
    </Canvas3D>
  );
}
```

In production UI, bind `recover.update(n => n + 1)` to a retry button outside the canvas so recovery remains clickable after renderer faults. `recover` starts at `0` and triggers a rebuild on each increment.

| `RendererState.state` | Handling |
| --- | --- |
| `"ready"` | Current generation completed its first scene commit (`generation` starts at `1`, increments on rebuild, resets on remount) |
| `"recovering"` | Rebuild in progress; waiting for `"ready"` (async models may still be loading) |
| `"failed"` | Canvas initialization or rendering error; fix the cause and increment `recover` |
| `"deviceLost"` | Shared GPU device is lost; stop submitting to the old device until the host provides a new device or restarts |

- `"failed"` and `"deviceLost"` carry an optional `message` and also emit `onFault`. Validation errors and model load failures use `onFault` / `onError` and do not require rebuilding the renderer.
- Rebuilds replay the last validated scene, camera framing, orbit state, and scene rotation; glTF models reload (possibly re-firing `onLoad`), animations restart from declared props, and in-flight raycasts or benchmarks are dropped.
- All canvases share the NSH GPU device and queue while owning separate Bevy worlds and assets.

## Performance Monitoring and Benchmarks

```tsx
import { signal } from "nsh";
import { Canvas3D, Box, type Benchmark, type PerformanceStats } from "nsh-bevy";

export function Probe() {
  const command = signal<Benchmark>({ run: 1, warmup: 5, frames: 30 });
  function report(s: PerformanceStats) {
    console.log(s.run, s.fps, s.cpuMs, s.p95Ms, s.gpuSpanMs);
  }
  return (
    <Canvas3D renderMode="demand" benchmark={command()}
      onStats={report} onBenchmark={report} onFault={console.error}>
      <Box />
    </Canvas3D>
  );
}
```

- `renderMode` defaults to `"demand"`, pausing continuous redraws when idle (while still driving animations, asset loads, warmup frames, and benchmarks). `"always"` redraws continuously.
- `onStats` reports roughly every 500 ms during active rendering plus one final sample on idle (`run: 0`), without forcing continuous rendering.
- `benchmark` uses an incrementing positive `run` (default `warmup: 5` clamped to `0..=600`, `frames: 30` clamped to `1..=3600`), pauses live `onStats` during sampling, and emits one final `onBenchmark` report. Clear the prop or set `run: 0` to cancel.
- For repeatable comparisons, fix build profile, camera, scene, viewport size, and power mode, run three trials per tier, and compare medians. Do not use absolute headless FPS as a cross-machine assertion threshold.

| `PerformanceStats` Field | Meaning |
| --- | --- |
| `run`, `frames`, `fps`, `idle` | Run ID, sampled frame count, frame rate over first-to-last frame start interval (`0` when idle or single-frame), and idle flag |
| `cpuMs`, `p95Ms`, `cpuSamplesMs` | Mean, P95, and up to 30 ordered recent native render-callback durations in ms (includes Bevy update/submit; excludes TSX prep and presentation) |
| `gpuSpanMs` | Latest asynchronously read-back GPU queue timestamp span in ms (`null` if unavailable or unsupported) |
| `syncMs`, `full`, `changedNodes`, `positionsSent` | Latest native decode/validate/apply duration in ms, full-snapshot flag, total added/changed/removed nodes, and coordinate triples sent across the bridge |
| `pickUs` | Latest native picking duration in microseconds (`null` before first pick) |
| `width`, `height`, `adapter` | Physical pixel dimensions and GPU adapter name |
| `instances`, `batches`, `entities` | Batched member count, `Instances` batch count, and total Bevy main-world entities |
| `meshes`, `materials`, `images`, `models`, `clips` | Main-world asset counts (includes Bevy default assets; compare against an empty canvas baseline) |

Running `.\dev.ps1 bench` or `./dev.sh bench` benchmarks linear vs. BVH CPU picking (cold build + 40 fixed rays median/P95), 10,000-instance full-array vs. sparse-update patching, plus `Performance.test.tsx`, `ExtensionBench.test.tsx`, and `SimulationBench.test.tsx`.

## Local Verification

Run `.\dev.ps1 verify` (Windows) or `./dev.sh verify` (macOS / POSIX) from the repository root to execute `nsh check`, public TypeScript API checks (`tsc -p tsconfig.json --noEmit`), `cargo fmt --check`, Clippy (`--no-default-features` and default), Rust feature tests, all 18 Playground headless UI suites, and screenshot pixel-sampling checks. For local source-archive verification, see [Compatibility & Local Distribution](distribution.md).

[tests/public-api.ts](../tests/public-api.ts) validates both valid component compositions and `@ts-expect-error` negative cases. The 18 Playground suites cover `App`, `Lighting`, `Simulation`, `Field`, `Performance`, `Runtime`, `Navigation`, `Resources`, `Extensions`, `Workshop`, `Compare`, `Twin`, `Editor`, `Inspect`, `Quality`, `Detail`, `Archive`, and `Render`, alongside the Windows-only `dx12_recovery` test.

Screenshot verification runs automatically via `verify-*.ps1` (Windows) or [verify-screenshots.py](../examples/playground/scripts/verify-screenshots.py) (macOS / POSIX), comparing sampled 3D viewport regions to confirm both expected visual changes and idle stability.

## Standalone App Checklist

In an external NSH app, install via `nsh add --path /path/to/nsh-bevy`, copy sample assets (`pump.glb`, `weave*.png`, `softbox.hdr`) into `assets/` as needed, and verify:

1. Mount a `64 × 64` `Instances` grid (`count === 4096`, `instanceCount === 4096`, `batchCount === 1`).
2. Unmount the grid and mount `pump.glb` (`count === 1`, batch/instance counts `0`, `onLoad` lists `Disassemble` and `Inspect`).
3. Play `animation={{ clip: "Inspect", loop: false }}` once, verify it holds the expanded pose at completion, then pause and increment `restart` to restore frame 0.
4. Switch back to the grid and click repeatedly to confirm callbacks come only from the currently mounted instance.

## Scope and Limitations

Verified on Windows x64 (DX12), macOS Apple Silicon (Metal), and Chrome WebGPU (`wasm32`) for single-canvas and same-window dual-canvas apps using local path or extracted archive dependencies. Linux, mobile, multi-window setups, real GPU driver-reset host recovery, and skinned/morph-target mesh picking are not yet verified. glTF models with external buffers or textures must preserve their relative directory layout inside `assets/`.

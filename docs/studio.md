# App Studio Guide

Run `.\dev.ps1 run` (Windows) or `./dev.sh run` (macOS / POSIX) from the repository root and open **App Studio**. Every tab uses only public exports from `nsh-bevy`.

## Simulation

[Simulation.tsx](../examples/playground/src/Simulation.tsx) starts paused. Click **Start Sim** to watch the ball drop, bounce, and fall asleep; **Reset Ball** restores its initial pose and pauses physics. Enabling particles runs the right-hand emitter independently—pausing physics does not pause particle emission. Click the 3D text, ball, or platform—or pick an item in the Scene Inspector—to inspect world position and linear velocity. Use **Focus Object** to zoom in on mesh bounds and **Reset View** to pull back. Particles have no mesh bounds to focus.

From the home screen, open **Lighting & Animation** and click **Seek 1s** to jump to an intermediate disassembly pose, or **First Frame** to rewind. See [Physics, Particles, and 3D Text](api.md#physics-particles-and-3d-text) for parameters and limits.

## Extensions

Open [Extensions.tsx](../examples/playground/src/Extensions.tsx) to see a custom-shaded sphere and a live secondary-camera screen side by side. Toggle **Wide Bands**, **Fine Bands**, and **Standard**, rotate the turntable, and switch between **Front Shot** and **Side Shot** (affecting only the screen feed). Enable **Duotone** to apply full-screen post-processing to the main view, then click **Rebuild Canvas** to verify recovery of the screen, shader material, and camera state. Clicking the sphere and screen selects each object independently.

See [Extensions and Custom Materials](api.md#extensions-and-custom-materials) for built-in parameters and [Native Plugin Integration](extensions.md) for linking custom Rust plugins.

## Digital Twin & Measurement

[Twin.tsx](../examples/playground/src/Twin.tsx) simulates pump telemetry every second. Click **Motor Alert** or the red 3D marker to focus the drive motor; switch overlays to **Measure** to display base length and flange angle.

- Pass a controller from `createCameraController()` to `Canvas3D`. After the first frame, `camera.project([x, y, z])` maps world coordinates to logical canvas coordinates plus reverse-Z depth (`null` outside view). `camera.unproject([x, y, depth])` maps back to world coordinates. The last frame's projection is retained until unmount.
- `Html3D` centers NSH child controls at the current `Group`'s `position` with a logical-point `offset`. `interactive` defaults to `false` (enable it for clickable controls). `distanceFactor` divides by camera distance to scale the overlay, clamped to `0.25–4×`. `Label3D` displays plain `text`. Each canvas supports at most 256 projected anchors; `occlude` runs CPU raycasts per anchor and adds per-frame cost. `Marker3D` renders a pickable 3D sphere.
- `DistanceMeasure` takes `start` and `end`, treating 1 local unit as 1 meter (`m`, `cm`, or `mm`). `AngleMeasure` adds `vertex` and reports the angle ≤ 180°. Both measure input coordinates directly (unaffected by parent scale). Measurement lines are scene geometry, count as objects, and can occlude rays.

## Transform Editor

**Perspective** and **Orthographic** keep the same viewing direction; **Front** transitions to an orthographic camera facing along −Z. In **Translate** mode, drag the part directly to move along the screen plane captured at pointer down (free movement, while snapping applies to axis gizmos and sidebar nudging). Axes shorter than 8 logical points in screen projection hide temporarily so they do not obscure the center.

[Editor.tsx](../examples/playground/src/Editor.tsx) binds one `TransformValue` (`position`, `rotation`, `scale`) to both the object and `TransformControls`. `onChange` updates the preview, `onCommit` ends a drag, and `onDragging` disables orbit controls during gizmo manipulation. `translate` moves along the projected axis, `rotate` turns 1° per logical point along the handle, and `scale` adjusts by `0.01` per point (clamped positive). `snap` sets the step in local units, radians, or scale (`0` disables snapping). Handles operate in the target's parent frame; use `adjustTransform` for keyboard/sidebar nudging when handles overlap. Instead of Bevy's `TransformGizmoPlugin` (which expects a `PrimaryWindow` and pointer grab), this combines NSH pan gestures with Bevy transforms.

## Assembly Inspect

Setting `clip={{ normal: [0, 0, 1], offset: 0 }}` on a `ModelNode` keeps the half-space where the node's local projection onto the unit normal is `<= offset`. Children inherit clipping by default. Clipping supports readable static triangle meshes with float attributes (up to 3,000,000 indices per primitive) and does not support skinned, morphed, or animated-bone meshes. Cut faces are uncapped. Adjusting the plane re-slices on the CPU, so avoid per-frame updates; removing `clip` restores the shared original mesh. Unlike Bevy's global camera near plane, instance clipping interpolates attributes and shares results across rendering, picking, and framing.

[Inspect.tsx](../examples/playground/src/Inspect.tsx) configures exploded offsets by part name and uses `visible` and translucent material overrides for **Isolate** and **X-Ray**. X-Ray mode still picks translucent foreground parts.

## Quality

`Camera3D.effects` wraps Bevy HDR, Bloom, SSAO, and FXAA. `antiAlias` accepts `"msaa4"` (default), `"fxaa"`, or `"off"`. `toneMapping` accepts `"none"` (default), `"reinhard"`, or `"aces"`. `bloom` ranges from `0` to `1` (default `0`). `ssao` defaults to `false` and requires `fxaa` or `off` plus at least 5 storage textures per shader stage. Off-screen geometry does not contribute to screen-space ambient occlusion. Enabling post-processing allocates intermediate textures and adds GPU cost. See [Quality.tsx](../examples/playground/src/Quality.tsx).

## LOD & Budget

`LOD` in [Detail.tsx](../examples/playground/src/Detail.tsx) accepts local `position`, bounding sphere `radius`, switch `distance`, `maxDistance`, and `near` / `far` subtree factories. Bevy's `Frustum` and `VisibilityRange` decide the next mounted branch after camera updates using half-open world-distance intervals. Branches outside the frustum unmount completely and reload asynchronously via `AssetServer` when returning, which may briefly show empty space during transitions. Ensure `radius` covers the full branch. `LOD` shares the 256-anchor limit with spatial overlays; regular meshes continue using Bevy's built-in frustum culling.

Each `Canvas3D` accepts one `SceneBudget` (`instances`, `vertices`, `models`, and `textures` for distinct texture path/usage pairs, excluding embedded glTF textures). Exceeding any limit rejects the scene update via `onFault` until corrected. Budgets tighten existing caps and do not measure raw VRAM bytes.

## Archive

[Archive.tsx](../examples/playground/src/Archive.tsx) manages scene edits via `createSceneHistory`. Click an object to select it, move it, and test undo/redo. Export JSON into the text field to copy, edit, or re-import, or persist to local NSH `Storage` under one app key.

`SceneDocument` stores the initial `camera` and up to 512 `objects` (`box`, `sphere` with `color`, or `model` with a relative `src` inside `assets/`), each with unique `id`, `position`, `rotation`, and positive `scale`. `SceneObjects` mounts the camera and objects. `importScene` / `exportScene` validate fields, ranges, and paths up to 512,000 characters; model files must be supplied separately. `history.commit` records a full document snapshot (default limit 50 steps); editing after undo clears the redo branch, invalid imports leave history untouched, and `current()` should be treated as read-only.

Unlike Bevy's `DynamicWorld` (which targets ECS internals), this serializes a portable declarative subset—excluding callbacks, orbit offsets, GPU resources, animation time, nested groups, and arbitrary TSX.

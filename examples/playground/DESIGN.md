# Scene Playground Design Notes

The Playground demonstrates how a single NSH `gpuView` responds to declarative 3D scene updates. The 3D viewport takes all remaining space on the left, with a bottom status bar reporting the active GPU backend, physical dimensions, and rendered entity count. The right control panel is 320 logical points wide. The window supports standard moving and resizing with a minimum content size of `820 × 604`.

The UI uses NSH's built-in semantic light/dark theme tokens: `background` and `foreground` for the window, `card` for panels, `muted` with `background` selected state for toggle options, `primary` for primary actions, and `destructive` for errors. 3D material colors are scene data independent of the UI theme. Controls in `src/ui` wrap `Button` and `ToggleGroup` / `Toggle` to preserve keyboard focus and accessibility state.

## Motion

Transform Editor reuses App Studio's segmented choices to switch between Perspective, Orthographic, and Front views. Projection changes apply immediately while camera pose eases in Bevy over 420 ms (instant when reduced motion is enabled). In Translate mode, dragging a part slides it along the screen plane and commits on release; axis gizmos and sidebar nudging remain available for precision edits.

RuntimeLab uses the same canvas + sidebar layout with keyboard-accessible actions for starting/pausing the rotor, raising/lowering the guard, and resetting. The rotor starts stationary, subscribes to frame ticks only while active, and unsubscribes on pause or unmount. The guard and side rails animate together over 650 ms with `cubicInOut` (instant with reduced motion); reset restores immediately.

- Continuous rotation uses Rust's frame clock at `0.28`, `0.62`, or `1.35` rad/s. Pausing stops continuous rendering and resuming does not catch up paused time. Initial rotation is paused when reduced motion is enabled.
- Segmented options update selection immediately. Buttons provide hover/press feedback and visible keyboard focus outlines.
- Model, palette, and viewport resize changes apply on the next frame submission; reset restores default settings and rotation.

## Stage 2 · Hierarchy, Camera, and Models

Left-drag orbits, right-drag pans, and scroll zooms directly without inertia. Switching models resets view and rotation so the new model faces forward. Reset restores both camera and scene rotation. Model choices include a local glTF spacecraft (`aster.glb`); pose options demonstrate group rotation and scaling. Load errors appear in the status bar.

## Stage 3 · Picking, Events, and Materials

Model choices include an interactive Equipment scene using existing semantic colors, `Action`, and `Choices`. Selected equipment appears below the canvas and shell finish options appear in the sidebar. Hovering increases emissive brightness immediately; clicking selects the unit and updates status; clicking empty background clears selection. Equipment starts stationary with no idle animation.

## Stage 4 · 3D Device Viewer

Accessible from Scene Controls, the viewer places a scrollable part tree on the left, the pump assembly in the center, and part attributes/actions on the right. Tree rows use semantic buttons with keyboard support and muted highlight state shared with the canvas. Amber highlight is scene data. Loading states show inline feedback and errors keep navigation back to Scene Controls available.

Motion checklist:
- Buttons and tree rows use standard hover, press, and focus feedback.
- Hovering or selecting a part highlights on the next frame and restores previous selection or base material on leave. Hide, alert material, and reset update entities immediately.
- Focus, fit, and reset frame directly without idle spin or flight animations so reduced-motion behavior stays predictable.

## Stage 5 · Lighting & Animation

Opens from Scene Controls with the pump disassembly animation and shadows on the left, and playback, speed, light type, shadow, and helper controls on the right. Playback starts paused on frame 0; playing interpolates clip time, pausing holds pose, and seeking or rewinding jumps cleanly. Lighting and helpers update on the next frame.

## Stage 6 · Batched Field

Placed alongside Lighting & Animation, Batched Field uses the left-canvas / right-panel layout to display native-confirmed batch count, instance count, and picked index. Scale and palette changes apply on the next scene commit. The field starts stationary and draws continuously only when rotation is toggled on. Center instance selection is accessible via keyboard.

## Stage 8 · Performance Lab

Keeps the canvas on the left and a scrollable control/telemetry sidebar on the right. Starts idle; users can change instance scale, swap materials, test picking, release/restore instances, or run a fixed 30-frame benchmark after 5 warmup frames. Metrics come strictly from native callbacks with CPU and GPU queue timings separated (`—` when unavailable). Frame history bars use the primary theme color. Continuous rendering runs only during active benchmarking or Continuous mode.

## Stage 9 · Dual Canvas

Displays two independent side-by-side previews of the pump assembly with top bar controls to toggle single-pane layout or return home, and per-pane controls below each canvas to focus, reset, or rebuild. Loading, recovery, and errors show inline status text. Both canvases start stationary with direct orbit and instant focus/rebuild updates.

## Stage 10 · Material Workshop

Highlights a textured custom surface (`Trefoil Knot` / `Torus`) surrounded by a pickable 3D `Line` path, with a scrollable sidebar on the right. Switching geometry, material finish, or HDR environment updates in place and displays confirmed vertex and object counts. Renders on demand with OrbitControls and full keyboard support for options, path toggle, and view reset.

## Spatial Interaction & Editing

Uses the shared right sidebar and controls. Digital Twin projects native overlay cards and measurements anchored to the 3D model, hiding occluded anchors and focusing only on explicit user action. Transform Editor updates immediately on drag with no synthetic transitions on snap, undo, or load. Assembly Inspect, Quality, and LOD & Budget respond directly to control changes and camera movement.

## Stage 15 · Simulation & Inspector

Starts paused with a warm rigid-body ball on the left, cyan particles on the right, and extruded 3D text above. The scrollable sidebar reuses `Action` and `NodeRow` with keyboard focus support. Selecting objects on canvas or in the Scene Inspector displays world position and velocity formatted to two decimals, plus text status for sleep, pause, and faults.

## Stage 14 · Extensions

**App Studio → Extensions** displays the custom-shaded sphere and live secondary-camera screen side by side. The scrollable sidebar controls sphere shading, turntable rotation, secondary camera angle, screen visibility, full-screen duotone post-processing, and canvas rebuilds. Click feedback and canvas generation render as text; faults use the destructive color token.

## Stage 13 · Resources & Sparse Instance Updates

The standalone fixture renders three trapezoid tiles sharing one custom `MeshData`, updating the middle instance's position, rotation, scale, and color via sparse `updates`. Status text below reports preload state, object/asset counts, transferred positions, and raycast results. All actions apply immediately without automatic animations.

import { AnimatedValue, View, Text, cleanup, computed, context, gpuView, signal, type JSX, type MouseEvent, type PressEvent, type WheelEvent } from "nsh";
import "nsh-bevy-native";
import { createRuntime, Runtime, transformValue, type ObjectRef, type Transition } from "./runtime";
import { createRaycaster, publicHit, type Hit, type Raycaster, type RayHit, type RayRequest, type RayResult } from "./raycast";
export type { RayInput, RayHit, Raycaster } from "./raycast";
export { createObjectRef, useFrame, useScene, type ObjectHandle, type ObjectRef,
  type SceneRuntime, type FrameState, type Transition } from "./runtime";

export type Vec2 = readonly [number, number];
export type Vec3 = readonly [number, number, number];
/** Last submitted scene snapshot. This event is not a GPU completion fence. */
export interface FrameInfo {
  width: number;
  height: number;
  /** Number of primitives, individual batch members and glTF instances. */
  count: number;
  /** Number of members across all Instances nodes. */
  instanceCount: number;
  /** Number of logical Instances nodes, independent of draw calls. */
  batchCount: number;
  backend: string;
}

export interface TransformProps {
  position?: Vec3;
  /** Local XYZ Euler angles in radians. */
  rotation?: Vec3;
  scale?: number | Vec3;
}

interface Local extends TransformValue {
  parent?: number;
}

function local(props: TransformProps, parent?: number): Local {
  return { parent, ...transformValue(props) };
}

type Node =
  | { type:"budget"; spec: SceneBudgetProps }
  | { type: "camera"; position: Vec3; effects?: CameraEffects; lens: Omit<Camera3DProps, "position" | "effects" | "projection"> & { orthographic: boolean } }
  | { type: "light"; position: Vec3; illuminance: number; shadows: boolean; color?: string }
  | { type: "decor"; spec: Record<string, unknown> }
  | { type: "group"; id: number; local: Local; native?: ExtensionCall }
  | { type: "postProcess"; effect: ExtensionCall }
  | { type: "model"; id: number; local: Local; source: { src: string; scene?: number }; nodes: NodeOverride[]; animation?: AnimationProps }
  | { type: "geometry"; id: number; local: Local; data: GeometryData; material: StandardMaterialProps; surface?: ExtensionCall }
  | { type: "panorama"; spec: EnvironmentMapProps }
  | { type: "preload"; id: number; src: string; kind: AssetKind }
  | { type: "batch"; id: number; local: Local; shape: "box" | "sphere"; positions: readonly Vec3[]; attributes: InstanceAttributes; updates?: readonly InstanceUpdate[]; custom: boolean; data?: GeometryData; size: Vec3; material: StandardMaterialProps }
  | { type: "solid"; id: number; local: Local; shape: "box" | "sphere"; size: Vec3; material: StandardMaterialProps; surface?: ExtensionCall };

type Reader = { key: number; read: () => Node };
type Patch = { interactive: boolean; revision: number; base: number; changed: { key: number; node: unknown }[]; removed: number[] };
type Profile = { inspect: boolean; live: boolean; always: boolean; run: number; frames?: number; warmup?: number };

export interface Benchmark {
  /** Change this positive integer for each run. */
  run: number;
  frames?: number;
  warmup?: number;
}

export interface PerformanceStats {
  /** Zero for a live report. */
  run: number;
  frames: number;
  fps: number;
  idle: boolean;
  cpuMs: number;
  /** Last 30 native render durations in chronological order. */
  cpuSamplesMs: readonly number[];
  p95Ms: number;
  /** Latest non-blocking queue timestamp interval, including gaps between submissions. */
  gpuSpanMs: number | null;
  pickUs: number | null;
  syncMs: number;
  changedNodes: number;
  positionsSent: number;
  full: boolean;
  width: number;
  height: number;
  adapter: string;
  entities: number;
  instances: number;
  batches: number;
  meshes: number;
  materials: number;
  images: number;
  models: number;
  clips: number;
}
type AssetKind = "gltf" | "color" | "data" | "panorama";
type AssetEvent = { id: number; state: "ready" | "error"; error?: string };
type AssetListener = (event: AssetEvent) => void;
type Register = (read: (id: number, parent?: number) => Node, props?: ObjectProps, listener?: AssetListener) => number;
const Scene = context<Register | undefined>(undefined);
const Parent = context<number | undefined>(undefined);

export interface OrbitControlsProps {
  enabled?: boolean;
  target?: Vec3;
  minDistance?: number;
  maxDistance?: number;
}

const Controls = context<((props: OrbitControlsProps) => void) | undefined>(undefined);

export function OrbitControls(props: OrbitControlsProps) {
  const attach = Controls();
  if (!attach) throw new Error("OrbitControls must be mounted inside Canvas3D");
  attach(props);
  return null;
}

interface OrbitState {
  yaw: number;
  pitch: number;
  zoom: number;
  pan: [number, number];
}
interface ViewState extends OrbitState {
  target: Vec3;
  minDistance: number;
  maxDistance: number;
}

// Keep camera gestures separate from the potentially large scene snapshot.
function createOrbit(reset: () => number) {
  const controls = signal<OrbitControlsProps | undefined>(undefined);
  const initial = (): OrbitState => ({ yaw: 0, pitch: 0, zoom: 0, pan: [0, 0] });
  const state = signal({ reset: reset(), value: initial() });
  const read = () => state().reset === reset() ? state().value : initial();
  const write = (value: OrbitState) => state.set({ reset: reset(), value });
  let last: MouseEvent | undefined;
  function attach(props: OrbitControlsProps) {
    if (controls()) throw new Error("Only one OrbitControls is allowed per canvas");
    controls.set(props);
    cleanup(() => { controls.set(undefined); write(initial()); last = undefined; });
  }
  function view(): ViewState | null {
    const c = controls();
    if (!c) return null;
    return { ...read(), target: c.target ?? [0, 0, 0],
      minDistance: c.minDistance ?? 0.25, maxDistance: c.maxDistance ?? 200 };
  }
  const enabled = () => !!controls() && controls()?.enabled !== false;
  const clear = () => { last = undefined; };
  function move(e: MouseEvent) {
    const prev = last;
    last = e;
    // Hover can end between moves while Windows still has pointer capture.
    // Start a fresh delta chain for each button and clear it on release.
    if (!e.pressedButton || prev?.pressedButton !== e.pressedButton || !enabled()) return;
    const dx = e.position.x - prev.position.x;
    const dy = e.position.y - prev.position.y;
    const s = read();
    if (e.pressedButton === "right" || (e.pressedButton === "left" && e.modifiers.shift)) {
      const k = Math.exp(s.zoom) * 0.0018;
      write({ ...s, pan: [s.pan[0] - dx * k, s.pan[1] + dy * k] });
    } else if (e.pressedButton === "left") {
      write({ ...s, yaw: s.yaw - dx * 0.009, pitch: Math.max(-3.1, Math.min(3.1, s.pitch + dy * 0.009)) });
    }
  }
  function wheel(e: WheelEvent) {
    if (!enabled()) return;
    const s = read();
    const delta = e.delta.y * (e.deltaMode === "lines" ? 0.06 : 0.002);
    write({ ...s, zoom: Math.min(6, Math.max(-6, s.zoom + delta)) });
  }
  return { attach, view, move, wheel, clear, reset: () => { clear(); write(initial()); } };
}

export interface PointerEvent3D extends RayHit {
  currentTargetId: string;
  screen: Vec2;
  /** Total displacement in the world plane parallel to the camera at press time. */
  dragDelta: Vec3;
  wheelDelta?: Vec2;
  wheelMode?: WheelEvent["deltaMode"];
  setPointerCapture(): void;
  releasePointerCapture(): void;
  stopPropagation(): void;
}

type Handler = (event: PointerEvent3D) => void;
export interface ObjectProps extends TransformProps {
  objectRef?: ObjectRef;
  id?: string;
  onClick?: Handler;
  onDoubleClick?: Handler;
  onContextMenu?: Handler;
  onWheel?: Handler;
  onPointerEnter?: Handler;
  onPointerLeave?: Handler;
  onPointerMove?: Handler;
  onPointerDown?: Handler;
  onPointerUp?: Handler;
  onDragStart?: Handler;
  onDrag?: Handler;
  onDragEnd?: Handler;
}

type PointerKey = Extract<keyof ObjectProps, `on${string}`>;
interface Request { seq: number; x: number; y: number }
interface Pick { seq: number; kind: "hover" | "click"; hit: Hit | null }
interface Gesture {
  start: Vec2;
  view: Projection | null;
  pending: boolean;
  hit?: Hit;
  captured?: number;
  dragging?: boolean;
  first?: MouseEvent;
  last?: MouseEvent;
  release?: Vec2;
}
type Located = { position: PressEvent["position"] };
const screenPoint = (e: Located): Vec2 => [e.position.x, e.position.y];

function createPointer(canvas: Canvas3DProps, view: () => Projection | null, orbit: ReturnType<typeof createOrbit>) {
  const nodes = new Map<number, { props: ObjectProps; parent?: number }>();
  const hover = signal<Request | null>(null);
  const click = signal<Request | null>(null);
  const gestures = signal(0);
  let hoverListeners = 0, clickListeners = 0, wheelListeners = 0, menuListeners = 0;
  let previous: Hit | null = null;
  let seq = 0, canceled = 0, double = 0;
  let gesture: Gesture | undefined;
  let start: Vec2 | undefined;
  let dragged = false;

  function path(hit: Hit | null) {
    const result: number[] = [];
    for (let id = hit?.id; id !== undefined; id = nodes.get(id)?.parent) result.push(id);
    return result;
  }
  const label = (id: number) => nodes.get(id)?.props.id ?? String(id);
  const rays = createRaycaster(id => nodes.has(id) ? label(id) : undefined);
  function probe(xy: Vec2, done: (hit?: Hit) => void) {
    rays.query(xy).then(hits => done(hits[0]), () => done());
  }
  function dispatch(key: PointerKey, hit: Hit, ids: number[], xy?: Vec2, g?: Gesture, wheel?: WheelEvent) {
    let stopped = false;
    const surface = publicHit(hit, label(hit.id));
    const p = key === "onClick" || key === "onDoubleClick" ? click() : hover();
    const screen: Vec2 = xy ?? (p ? [p.x, p.y] : [0, 0]);
    let dragDelta: Vec3 = [0, 0, 0];
    if (g?.view && g.hit) {
      const depth = project(g.view, g.hit.position)?.[2];
      if (depth) {
        const from = unproject(g.view, [g.start[0], g.start[1], depth]);
        const at = unproject(g.view, [screen[0], screen[1], depth]);
        if (from && at) dragDelta = delta(at, from);
      }
    }
    for (const current of ids) {
      nodes.get(current)?.props[key]?.({
        ...surface, currentTargetId: label(current), screen, dragDelta,
        wheelDelta: wheel && [wheel.delta.x, wheel.delta.y], wheelMode: wheel?.deltaMode,
        setPointerCapture() { if (g) g.captured = current; },
        releasePointerCapture() { if (g?.captured === current) g.captured = undefined; },
        stopPropagation() { stopped = true; },
      });
      if (stopped) break;
    }
    return stopped;
  }
  function transition(hit: Hit | null) {
    const before = previous;
    previous = hit;
    const from = path(before);
    const to = path(hit);
    if (before) dispatch("onPointerLeave", before, from.filter(id => !to.includes(id)));
    if (hit) dispatch("onPointerEnter", hit, to.filter(id => !from.includes(id)));
  }
  function picked({ kind, hit, seq }: Pick) {
    if (hit && !nodes.has(hit.id)) return;
    if (kind === "click") {
      if (hit) {
        dispatch("onClick", hit, path(hit));
        if (seq === double) dispatch("onDoubleClick", hit, path(hit));
      } else canvas.onPointerMissed?.();
    } else if (seq > canceled) {
      transition(hit);
      if (hit) dispatch("onPointerMove", hit, path(hit));
    }
  }
  function leave() {
    canceled = seq;
    transition(null);
  }
  function drag(g: Gesture, xy: Vec2) {
    if (!g.hit || !g.captured || !nodes.has(g.hit.id)) return;
    const ids = path(g.hit);
    const captured = ids.slice(ids.indexOf(g.captured));
    if (!g.dragging && Math.hypot(xy[0] - g.start[0], xy[1] - g.start[1]) > 4) {
      g.dragging = true;
      dispatch("onDragStart", g.hit, captured, g.start, g);
    }
    dispatch("onPointerMove", g.hit, captured, xy, g);
    if (g.dragging) dispatch("onDrag", g.hit, captured, xy, g);
  }
  function finish(g: Gesture, xy: Vec2) {
    if (g.hit && g.captured && nodes.has(g.hit.id)) {
      const ids = path(g.hit);
      const captured = ids.slice(ids.indexOf(g.captured));
      if (g.dragging) dispatch("onDragEnd", g.hit, captured, xy, g);
      dispatch("onPointerUp", g.hit, captured, xy, g);
    } else {
      probe(xy, hit => { if (hit) dispatch("onPointerUp", hit, path(hit), xy); });
    }
    orbit.clear();
  }
  function move(e: MouseEvent) {
    const { x, y } = e.position;
    if (e.pressedButton) {
      if (!dragged && start && Math.hypot(x - start[0], y - start[1]) > 4) {
        dragged = true;
        leave();
      }
      const g = gesture;
      if (g && e.pressedButton === "left") {
        // A short gesture may finish before the GPU view responds to the press.
        if (g.pending) {
          g.first ??= e;
          g.last = e;
          return;
        }
        if (g.captured) return drag(g, [x, y]);
      }
    } else if (hoverListeners) hover.set({ x, y, seq: ++seq });
    orbit.move(e);
  }
  function down(e: PressEvent) {
    start = screenPoint(e);
    dragged = false;
    if (!gestures()) return;
    const g: Gesture = { start, pending: true, view: view() };
    gesture = g;
    probe(start, hit => {
      g.pending = false;
      if (hit) {
        g.hit = hit;
        const ids = path(hit);
        g.captured = ids.find(id => {
          const p = nodes.get(id)?.props;
          return p && (p.onDrag || p.onDragStart || p.onDragEnd);
        });
        dispatch("onPointerDown", hit, ids, g.start, g);
      }
      if (g.last) {
        if (g.captured) drag(g, screenPoint(g.last));
        else if (g.first) { orbit.move(g.first); orbit.move(g.last); }
      }
      if (g.release) finish(g, g.release);
    });
  }
  function up(e: Located) {
    // NSH ends a press when the mouse crosses the drag threshold. Only a
    // physical mouse-up should finish a captured desktop drag.
    const g = gesture;
    gesture = undefined;
    orbit.clear();
    if (!g) return;
    if (g.pending) g.release = screenPoint(e);
    else finish(g, screenPoint(e));
  }
  function wheel(e: WheelEvent) {
    if (!wheelListeners) return orbit.wheel(e);
    const xy = screenPoint(e);
    probe(xy, hit => {
      if (!hit || !dispatch("onWheel", hit, path(hit), xy, undefined, e)) orbit.wheel(e);
    });
  }
  function menu(e: Located) {
    if (!menuListeners) return;
    const xy = screenPoint(e);
    probe(xy, hit => { if (hit) dispatch("onContextMenu", hit, path(hit), xy); });
  }
  function press(e: PressEvent) {
    if (!dragged && e.position && (clickListeners || canvas.onPointerMissed)) {
      click.set({ ...e.position, seq: ++seq });
      if (e.clickCount === 2) double = seq;
    }
  }
  function attach(id: number, props: ObjectProps, parent?: number) {
    const tracksHover = "onPointerMove" in props || "onPointerEnter" in props || "onPointerLeave" in props;
    const tracksClicks = "onClick" in props || "onDoubleClick" in props;
    const tracksPress = "onPointerDown" in props || "onPointerUp" in props ||
      "onDrag" in props || "onDragStart" in props || "onDragEnd" in props;
    if (tracksPress) gestures.update(n => n + 1);
    if ("onWheel" in props) wheelListeners++;
    if ("onContextMenu" in props) menuListeners++;
    if (tracksHover) hoverListeners++;
    if (tracksClicks) clickListeners++;
    nodes.set(id, { props, parent });
    cleanup(() => {
      if (tracksPress) gestures.update(n => n - 1);
      if ("onWheel" in props) wheelListeners--;
      if ("onContextMenu" in props) menuListeners--;
      if (tracksHover) hoverListeners--;
      if (tracksClicks) clickListeners--;
      if (previous?.id === id) previous = null;
      if (gesture?.hit?.id === id || gesture?.captured === id) gesture = undefined;
      nodes.delete(id);
    });
  }
  function models(events: ModelEvent[]) {
    for (const e of events) {
      const props = nodes.get(e.id)?.props as GLTFModelProps | undefined;
      if (!props || props.src !== e.src || (props.scene ?? null) !== e.scene) continue;
      if (e.error) props.onError?.(e.error);
      else if (e.nodes) props.onLoad?.({ id: label(e.id), src: e.src, scene: e.scene ?? undefined, nodes: e.nodes, animations: e.animations ?? [] });
    }
  }
  function find(name: string) {
    for (const id of nodes.keys()) if (label(id) === name) return id;
    return 0; // Reserved for a missing target, so a typo never frames the entire scene.
  }
  const interactive = () => !!(hoverListeners || clickListeners || gestures() || wheelListeners || menuListeners || canvas.onPointerMissed);
  return { interactive, label, attach, hover, click, picked, move, leave, down, up, menu, wheel, press, models, find,
    rays, needsView: gestures };
}

interface Focus { id?: number; node?: string; seq: number }
type Command = { id?: string; node?: string } | null;
const bindCamera = Symbol("bindCamera");

/** Create once per mounted Canvas3D with createCameraController(). */
export interface CameraController extends Raycaster {
  focus(id: string, nodeName?: string): void;
  project(point: Vec3): Vec3 | null;
  unproject(point: Vec3): Vec3 | null;
  fit(): void;
  reset(): void;
  [bindCamera](apply: (command: Command) => void, view: () => Projection | null, queries: Raycaster): void;
}

export function createCameraController(): CameraController {
  let read: () => Projection | null = () => null;
  let send: ((command: Command) => void) | undefined;
  let rays: Raycaster | undefined;
  function run(command: Command) {
    if (!send) throw new Error("CameraController is not attached to a Canvas3D");
    send(command);
  }
  return {
    [bindCamera](apply, view, queries) {
      if (send) throw new Error("CameraController can only be attached to one canvas");
      send = apply;
      read = view;
      rays = queries;
      cleanup(() => { send = undefined; rays = undefined; read = () => null; });
    },
    raycast: ray => rays?.raycast(ray) ?? Promise.reject(new Error("CameraController is not attached to a Canvas3D")),
    raycastAll: ray => rays?.raycastAll(ray) ?? Promise.reject(new Error("CameraController is not attached to a Canvas3D")),
    project: p => project(read(),p),
    unproject: p => unproject(read(),p),
    focus: (id, node) => run({ id, node }),
    fit: () => run({}),
    reset: () => run(null),
  };
}

export interface RendererState {
  state: "ready" | "recovering" | "failed" | "deviceLost";
  /** Counts native renderer initializations within this canvas. */
  generation: number;
  message?: string;
}

const Surface = gpuView<
  { anchors: Anchor[] | null; recover: number; scene: Patch; profile: Profile; orbit: ViewState | null; speed: number; reset: number; hover: Request | null; click: Request | null; focus: Focus | null; rays: RayRequest[] },
  { inspected: (Omit<SceneObjectInfo, "id" | "parent"> & { id: number; parent?: number })[]; projected: Projection; lifecycle: RendererState; synced: number; stats: PerformanceStats; rendered: FrameInfo; fault: string; picked: Pick; models: ModelEvent[]; assets: AssetEvent[]; rays: RayResult[] }
>("bevy.scene", {
  props: ["anchors", "recover", "scene", "profile", "orbit", "speed", "reset", "hover", "click", "focus", "rays"],
  events: ["inspected", "projected", "lifecycle", "synced", "stats", "rendered", "fault", "picked", "models", "assets", "rays"],
});

export interface SceneObjectInfo {
  id: string;
  parent?: string;
  kind: "group" | "mesh" | "model" | "instances" | "physics" | "dynamic" | "fixed" | "particles";
  position: Vec3;
  visible: boolean;
  velocity?: Vec3;
  sleeping?: boolean;
}

export interface Canvas3DProps {
  /** World-space snapshots of scene objects. No collection cost without a listener. */
  onInspect?: (objects: SceneObjectInfo[]) => void;
  children?: JSX.Element;
  class?: string;
  testID?: string;
  camera?: CameraController;
  /** Radians per second around the world Y axis. Zero stops continuous rendering. */
  speed?: number;
  /** Change the counter to restore the camera and the initial orientation. */
  reset?: number;
  /** Increment to rebuild only this canvas from the last validated scene. */
  recover?: number;
  onRendererState?: (info: RendererState) => void;
  renderMode?: "demand" | "always";
  benchmark?: Benchmark;
  onStats?: (stats: PerformanceStats) => void;
  onBenchmark?: (stats: PerformanceStats) => void;
  onRendered?: (frame: FrameInfo) => void;
  onPointerMissed?: () => void;
  onFault?: (message: string) => void;
}

export function Canvas3D(props: Canvas3DProps) {
  const overlay = createOverlay();
  const readers = signal<Reader[]>([]);
  const assets = new Map<number, AssetListener>();
  const orbit = createOrbit(() => props.reset ?? 0);
  const pointer = createPointer(props, overlay.view, orbit);
  const runtime = createRuntime(pointer.find, pointer.rays.api);
  let sent = new Map<number, Node>();
  let revision = 0;
  let acknowledged = 0;
  const scene = computed((): Patch => {
    // Native props may be coalesced. Only diff against a confirmed snapshot.
    const base = acknowledged === revision ? revision : 0;
    const next = new Map<number, Node>();
    const changed: Patch["changed"] = [];
    for (const { key, read } of readers()) {
      const node = read();
      next.set(key, node);
      const old = base ? sent.get(key) : undefined;
      if (node === old) continue;
      if (node.type === "geometry" && old?.type === "geometry" && sameGeometry(node.data, old.data)) {
        const { data, ...rest } = node;
        changed.push({ key, node: rest });
      } else if (node.type === "batch" && old?.type === "batch") {
        const { positions, attributes, data, ...rest } = node;
        const sameAttributes = attributes.rotations === old.attributes.rotations
          && attributes.scales === old.attributes.scales && attributes.colors === old.attributes.colors;
        changed.push({ key, node: {
          ...rest,
          ...(positions === old.positions ? {} : { positions }),
          ...(sameAttributes ? {} : { attributes }),
          ...(data && (!old.data || !sameGeometry(data, old.data)) ? { data } : {}),
        } });
      } else {
        changed.push({ key, node });
      }
    }
    const removed = base ? [...sent.keys()].filter(key => !next.has(key)) : [];
    sent = next;
    return { interactive: pointer.interactive(), revision: ++revision, base, changed, removed };
  });
  const profile = computed(() => ({
    inspect: !!props.onInspect, live: !!props.onStats, always: props.renderMode === "always",
    run: props.benchmark?.run ?? 0, frames: props.benchmark?.frames, warmup: props.benchmark?.warmup,
  }));
  let seq = 0;
  const framing = signal<{ reset: number; request: Focus } | null>(null);
  props.camera?.[bindCamera]((command) => {
    orbit.reset();
    framing.set(command ? {
      reset: props.reset ?? 0,
      request: { seq: ++seq, node: command.node, id: command.id === undefined ? undefined : pointer.find(command.id) },
    } : null);
  }, overlay.view, pointer.rays.api);
  function focus() {
    const f = framing();
    return f && f.reset === (props.reset ?? 0) ? f.request : null;
  }
  let nextId = 0;
  const register: Register = (read, object, listener) => {
    const id = ++nextId;
    if (listener) {
      assets.set(id, listener);
      cleanup(() => assets.delete(id));
    }
    const parent = Parent();
    if (object) pointer.attach(id, object, parent);
    const override = object && runtime.bind(id, object);
    const reader = { key: id, read: computed(() => {
      const node = read(id, parent);
      const patch = override?.();
      if (patch && "local" in node) node.local = { ...node.local, ...patch };
      return node;
    }) };
    readers.update((current) => [...current, reader]);
    cleanup(() => readers.update((current) => current.filter((r) => r !== reader)));
    return id;
  };

  return (
    <Scene.Provider value={register}>
      <View class={props.class ?? "flex-1"} style={{overflow:"hidden"}}>
      <Surface
        testID={props.testID}
        class="flex-1"
        anchors={props.camera || overlay.points().length || pointer.needsView() ? overlay.points() : null}
        rays={pointer.rays.requests()}
        onRays={pointer.rays.receive}
        onInspected={items => props.onInspect?.(items.map(item => ({
          ...item, id: pointer.label(item.id), parent: item.parent == null ? undefined : pointer.label(item.parent),
        })))}
        onProjected={v => overlay.view.set(v)}
        recover={props.recover ?? 0}
        onLifecycle={info => props.onRendererState?.(info)}
        scene={scene()}
        profile={profile()}
        onSynced={id => { acknowledged = id; }}
        onStats={s => s.run ? props.onBenchmark?.(s) : props.onStats?.(s)}
        orbit={orbit.view()}
        hover={pointer.hover()}
        click={pointer.click()}
        focus={focus()}
        onModels={pointer.models}
        onAssets={events => { for (const event of events) assets.get(event.id)?.(event); }}
        onPicked={pointer.picked}
        onPressDown={pointer.down}
        onPress={pointer.press}
        onMouseMove={pointer.move}
        onMouseLeave={pointer.leave}
        onMouseUp={e => { if (e.button === "left") pointer.up(e); else orbit.clear(); }}
        onContextMenu={pointer.menu}
        onWheel={pointer.wheel}
        speed={props.speed ?? 0}
        reset={props.reset ?? 0}
        onRendered={(frame) => props.onRendered?.(frame)}
        onFault={(message) => { pointer.rays.fail(message); props.onFault?.(message); }}
      />
      <Overlay.Provider value={overlay}>
        <Runtime.Provider value={runtime}>
          <Controls.Provider value={orbit.attach}>{props.children}</Controls.Provider>
        </Runtime.Provider>
      </Overlay.Provider>
      </View>
    </Scene.Provider>
  );
}

export interface AssetResource {
  readonly src: string;
  state(): "loading" | "ready" | "error";
  error(): string | undefined;
}

function preload(src: string, kind: AssetKind): AssetResource {
  const register = Scene();
  if (!register) throw new Error("Asset preloading must be used inside Canvas3D");
  const result = signal<AssetEvent | undefined>(undefined);
  register(id => ({ type: "preload", id, src, kind }), undefined, event => result.set(event));
  return { src, state: () => result()?.state ?? "loading", error: () => result()?.error };
}

/** Keep a glTF file and its dependencies loaded for the lifetime of this component. */
export function useGLTF(src: string): AssetResource {
  return preload(src, "gltf");
}

/** Use the same usage as the consuming material or environment map. */
export function useTexture(src: string, usage: Exclude<AssetKind, "gltf"> = "color"): AssetResource {
  return preload(src, usage);
}

function registerNode(read: Parameters<Register>[0], props?: ObjectProps) {
  const register = Scene();
  if (!register) throw new Error("3D nodes must be mounted inside Canvas3D");
  return register(read, props);
}

export interface GroupProps extends ObjectProps { children?: JSX.Element }

type ExtensionCall = { name: string; params: unknown };

export interface NativeComponentProps extends GroupProps {
  name: string;
  params?: Readonly<Record<string, unknown>>;
}

/** A transform group with a registered native Bevy component. */
export function NativeComponent(props: NativeComponentProps) {
  return nativeGroup(props, () => ({ name: props.name, params: props.params ?? {} }));
}

function nativeGroup(props: GroupProps, read: () => ExtensionCall) {
  const id = registerNode((id, parent) => ({
    type: "group", id, local: local(props, parent), native: read(),
  }), props);
  return <Parent.Provider value={id}>{props.children}</Parent.Provider>;
}

export interface PhysicsProps {
  children?: JSX.Element;
  gravity?: Vec3;
  paused?: boolean;
}

/** One shared Rapier world per canvas. */
export function Physics(props: PhysicsProps) {
  return nativeGroup(props, () => ({
    name: "physics", params: { gravity: props.gravity ?? [0, -9.81, 0], paused: props.paused ?? false },
  }));
}

export interface RigidBodyProps extends GroupProps {
  type?: "dynamic" | "fixed";
  size?: Vec3;
  radius?: number;
  velocity?: Vec3;
  angularVelocity?: Vec3;
  restitution?: number;
  friction?: number;
  reset?: number;
}

export function RigidBody(props: RigidBodyProps) {
  return nativeGroup(props, () => ({
    name: "rigidBody", params: {
      fixed: props.type === "fixed", size: props.size ?? [1, 1, 1], radius: props.radius,
      velocity: props.velocity ?? [0, 0, 0], angular: props.angularVelocity ?? [0, 0, 0],
      restitution: props.restitution ?? 0, friction: props.friction ?? 0.5, reset: props.reset ?? 0,
    },
  }));
}

export interface ParticleEmitterProps extends ObjectProps {
  count?: number;
  loop?: boolean;
  lifetime?: number;
  speed?: number;
  radius?: number;
  size?: number;
  acceleration?: Vec3;
  color?: string;
  seed?: number;
  restart?: number;
}

/** A single burst by default. Looping spreads count particles over each lifetime. */
export function ParticleEmitter(props: ParticleEmitterProps) {
  return nativeGroup(props, () => ({
    name: "particles", params: {
      count: props.count ?? 256, looping: props.loop ?? false, lifetime: props.lifetime ?? 1, speed: props.speed ?? 1,
      radius: props.radius ?? 0.1, size: props.size ?? 0.05, acceleration: props.acceleration ?? [0, 0, 0],
      color: props.color ?? "#FFFFFF", seed: props.seed ?? 1, restart: props.restart ?? 0,
    },
  }));
}

export interface ShaderMaterialProps {
  name: string;
  uniforms?: Readonly<Record<string, unknown>>;
}

export interface PostProcessProps extends ShaderMaterialProps {}

/** A registered fullscreen material for the main camera. */
export function PostProcess(props: PostProcessProps) {
  registerNode(() => ({ type: "postProcess", effect: { name: props.name, params: props.uniforms ?? {} } }));
  return null;
}

export function Group(props: GroupProps) {
  const id = registerNode((id, parent) => ({ type: "group", id, local: local(props, parent) }), props);
  return <Parent.Provider value={id}>{props.children}</Parent.Provider>;
}

export interface ModelNodeInfo {
  name: string;
  parent: string | null;
  meshCount: number;
  position: Vec3;
  rotation: Vec3;
  scale: Vec3;
}

export interface ModelInfo {
  id: string;
  src: string;
  scene?: number;
  nodes: ModelNodeInfo[];
  /** Embedded clip names ordered by glTF animation index. */
  animations: string[];
}

interface ModelEvent {
  id: number;
  src: string;
  scene: number | null;
  nodes?: ModelNodeInfo[];
  animations?: string[];
  error?: string;
}

/** Keep dot(normalize(normal), position) <= offset in the node's local frame. */
export interface ClippingPlane { normal: Vec3; offset: number }

export interface ModelNodeProps extends TransformProps {
  name: string;
  visible?: boolean;
  highlighted?: boolean;
  clip?: ClippingPlane;
  material?: StandardMaterialProps;
  children?: JSX.Element;
}

type NodeOverride = Omit<ModelNodeProps, "children">;
type PartReader = () => NodeOverride;
const Parts = context<((read: PartReader) => void) | undefined>(undefined);

export function ModelNode(props: ModelNodeProps) {
  const register = Parts();
  if (!register) throw new Error("ModelNode must be mounted inside GLTFModel");
  const material = useMaterial(props);
  register(() => {
    const s = props.scale;
    const m = material();
    return { name: props.name, visible: props.visible, highlighted: props.highlighted, clip: props.clip,
      position: props.position, rotation: props.rotation, scale: typeof s === "number" ? [s, s, s] : s,
      material: m ? paint(m) : undefined };
  });
  return <Material.Provider value={material.attach}>{props.children}</Material.Provider>;
}

export interface AnimationProps {
  /** Clip name or zero-based index from ModelInfo.animations. */
  clip: string | number;
  /** Seek in seconds when this value changes. */
  time?: number;
  /** Cross-fade when switching between playing clips. */
  fadeMs?: number;
  playing?: boolean;
  loop?: boolean;
  speed?: number;
  /** Increment to start over, even after a one-shot ends. */
  restart?: number;
}

export interface GLTFModelProps extends ObjectProps {
  animation?: AnimationProps;
  /** A .gltf or .glb path relative to the host's assets folder. */
  src: string;
  /** Zero-based scene index. Defaults to the file's default scene or its first scene. */
  scene?: number;
  children?: JSX.Element;
  onLoad?: (model: ModelInfo) => void;
  onError?: (message: string) => void;
}

export function GLTFModel(props: GLTFModelProps) {
  const parts = signal<PartReader[]>([]);
  function add(read: PartReader) {
    parts.update((all) => [...all, read]);
    cleanup(() => parts.update((all) => all.filter((p) => p !== read)));
  }
  registerNode((id, parent) => ({
    type: "model", id, local: local(props, parent), source: { src: props.src, scene: props.scene },
    nodes: parts().map((read) => read()),
    animation: props.animation ? {
      clip: props.animation.clip, playing: props.animation.playing ?? true, loop: props.animation.loop ?? true,
      speed: props.animation.speed ?? 1, restart: props.animation.restart ?? 0,
      time: props.animation.time, fadeMs: props.animation.fadeMs ?? 0,
    } : undefined,
  }), props);
  return <Parts.Provider value={add}>{props.children}</Parts.Provider>;
}

export interface CameraEffects {
  antiAlias?: "msaa4" | "fxaa" | "off";
  toneMapping?: "none" | "reinhard" | "aces";
  bloom?: number;
  ssao?: boolean;
}
export interface Camera3DProps {
  position: Vec3;
  effects?: CameraEffects;
  projection?: "perspective" | "orthographic";
  /** Vertical field of view in radians for a perspective camera. */
  fov?: number;
  /** Visible vertical span in world units at default orthographic zoom. */
  height?: number;
  near?: number;
  far?: number;
  transition?: Transition;
}

export function Camera3D(props: Camera3DProps) {
  registerNode(() => ({
    type: "camera", position: props.position, effects: props.effects,
    lens: {
      orthographic: props.projection === "orthographic", fov: props.fov, height: props.height,
      near: props.near, far: props.far,
      transition: props.transition && { durationMs: props.transition.durationMs, easing: props.transition.easing ?? "cubicInOut" },
    },
  }));
  return null;
}

export interface DirectionalLightProps { position: Vec3; illuminance?: number; color?: string; shadows?: boolean }

export function DirectionalLight(props: DirectionalLightProps) {
  registerNode(() => ({
    type: "light", position: props.position, illuminance: props.illuminance ?? 3100,
    color: props.color, shadows: props.shadows ?? false,
  }));
  return null;
}

function decoration(read: () => Record<string, unknown>) {
  registerNode(() => ({ type: "decor", spec: read() }));
  return null;
}

export interface AmbientLightProps { color?: string; brightness?: number }

export function AmbientLight(props: AmbientLightProps) {
  return decoration(() => ({ kind: "ambient", color: props.color ?? "#FFFFFF", brightness: props.brightness ?? 80 }));
}

export interface PointLightProps {
  position: Vec3;
  color?: string;
  intensity?: number;
  range?: number;
  shadows?: boolean;
}

function light(props: PointLightProps) {
  return { position: props.position, color: props.color ?? "#FFFFFF",
    intensity: props.intensity ?? 15000, range: props.range ?? 20, shadows: props.shadows ?? false };
}

export function PointLight(props: PointLightProps) {
  return decoration(() => ({ kind: "point", ...light(props) }));
}

export interface SpotLightProps extends PointLightProps { target?: Vec3; angle?: number }

export function SpotLight(props: SpotLightProps) {
  return decoration(() => ({ kind: "spot", ...light(props), target: props.target ?? [0, 0, 0], angle: props.angle ?? 0.6 }));
}

export interface GroundProps { size?: number; y?: number; color?: string }

export function Ground(props: GroundProps) {
  return decoration(() => ({ kind: "ground", size: props.size ?? 10, y: props.y ?? 0, color: props.color ?? "#465263" }));
}

export interface GridProps { size?: number; divisions?: number; y?: number; color?: string }

export function Grid(props: GridProps) {
  return decoration(() => ({ kind: "grid", size: props.size ?? 10, divisions: props.divisions ?? 20,
    y: props.y ?? 0.005, color: props.color ?? "#475468" }));
}

export interface AxesProps { size?: number; position?: Vec3 }

export function Axes(props: AxesProps) {
  return decoration(() => ({ kind: "axes", size: props.size ?? 1, position: props.position ?? [0, 0, 0] }));
}

export interface StandardMaterialProps {
  color?: string;
  metalness?: number;
  roughness?: number;
  opacity?: number;
  emissive?: string;
  emissiveIntensity?: number;
  reflectance?: number;
  clearcoat?: number;
  clearcoatRoughness?: number;
  doubleSided?: boolean;
  unlit?: boolean;
  alphaCutoff?: number;
  /** Relative paths inside assets. Color maps use sRGB, data maps are linear. */
  map?: string;
  normalMap?: string;
  /** Green = roughness, blue = metalness. Multiplied by scalar factors. */
  metallicRoughnessMap?: string;
  emissiveMap?: string;
  repeat?: Vec2;
  offset?: Vec2;
}

export interface SolidProps extends ObjectProps {
  color?: string;
  material?: StandardMaterialProps;
  children?: JSX.Element;
}

type MaterialChild = { standard: StandardMaterialProps } | { surface: () => ExtensionCall };
const Material = context<((child: MaterialChild) => void) | undefined>(undefined);

function attachSurface(surface: () => ExtensionCall) {
  const attach = Material();
  if (!attach) throw new Error("ShaderMaterial must be mounted inside Box, Sphere, or Mesh");
  attach({ surface });
  return null;
}

/** Select a native Bevy material by its registered name. */
export function ShaderMaterial(props: ShaderMaterialProps) {
  return attachSurface(() => ({ name: props.name, params: props.uniforms ?? {} }));
}

export interface RenderTextureProps {
  position: Vec3;
  target?: Vec3;
  width?: number;
  height?: number;
  fov?: number;
  background?: string;
}

/** Display another camera on this mesh. Screens are excluded from offscreen views. */
export function RenderTexture(props: RenderTextureProps) {
  return attachSurface(() => ({ name: "renderTexture", params: {
    position: props.position, target: props.target ?? [0, 0, 0], width: props.width ?? 512,
    height: props.height ?? 512, fov: props.fov ?? Math.PI / 4, background: props.background ?? "#101827",
  } }));
}

export function StandardMaterial(props: StandardMaterialProps) {
  const attach = Material();
  if (!attach) throw new Error("StandardMaterial must be mounted inside Box, Sphere, Mesh, Instances, or ModelNode");
  attach({ standard: props });
  return null;
}

function useMaterial(props: { material?: StandardMaterialProps }, allowSurface = false) {
  const child = signal<MaterialChild | undefined>(undefined);
  function attach(material: MaterialChild) {
    if ("surface" in material && !allowSurface) throw new Error("ShaderMaterial is only supported on Box, Sphere, and Mesh");
    if (child() || props.material) throw new Error("Only one material is allowed per geometry");
    child.set(material);
    cleanup(() => child.set(undefined));
  }
  const read = () => {
    const value = child();
    return value && "standard" in value ? value.standard : props.material;
  };
  read.surface = () => {
    const value = child();
    return value && "surface" in value ? value.surface() : undefined;
  };
  read.attach = attach;
  return read;
}

function paint(m?: StandardMaterialProps, color?: string) {
  return {
    color: m?.color ?? color ?? "#FFFFFF", metalness: m?.metalness ?? 0,
    roughness: m?.roughness ?? 0.55, opacity: m?.opacity ?? 1,
    emissive: m ? m.emissive ?? (m.emissiveMap ? "#FFFFFF" : "#000000") : undefined,
    emissiveIntensity: m?.emissiveIntensity, reflectance: m?.reflectance,
    clearcoat: m?.clearcoat, clearcoatRoughness: m?.clearcoatRoughness,
    unlit: m?.unlit, doubleSided: m?.doubleSided, alphaCutoff: m?.alphaCutoff,
    map: m?.map, normalMap: m?.normalMap, metallicRoughnessMap: m?.metallicRoughnessMap,
    emissiveMap: m?.emissiveMap, repeat: m?.repeat, offset: m?.offset,
  };
}

function solid(props: SolidProps, shape: "box" | "sphere", size: () => Vec3) {
  const material = useMaterial(props, true);
  registerNode((id, parent) => ({
    type: "solid", id, shape, local: local(props, parent), size: size(),
    surface: material.surface(), material: paint(material(), props.color),
  }), props);
  return <Material.Provider value={material.attach}>{props.children}</Material.Provider>;
}

interface InstanceAttributes {
  rotations?: readonly Vec3[];
  scales?: readonly (number | Vec3)[];
  colors?: readonly string[];
}

export interface InstanceUpdate extends TransformProps {
  index: number;
  color?: string;
}

export interface InstancesProps extends SolidProps, InstanceAttributes {
  /** Shared triangle mesh, taking precedence over shape. */
  geometry?: MeshData;
  /** Current sparse overrides. Removing an entry restores the base values. */
  updates?: readonly InstanceUpdate[];
  /** Local coordinates. Replace the array to update positions. */
  positions: readonly Vec3[];
  shape?: "box" | "sphere";
  /** Per-instance side lengths, or diameters for a sphere. */
  size?: Vec3;
}

export function Instances(props: InstancesProps) {
  const material = useMaterial(props);
  registerNode((id, parent) => ({
    type: "batch", id, local: local(props, parent), shape: props.shape ?? "box",
    custom: !!props.geometry, data: props.geometry && meshData(props.geometry),
    attributes: { rotations: props.rotations, scales: props.scales, colors: props.colors },
    updates: props.updates,
    positions: props.positions, size: props.size ?? [1, 1, 1], material: paint(material(), props.color),
  }), props);
  return <Material.Provider value={material.attach}>{props.children}</Material.Provider>;
}

export interface BoxProps extends SolidProps { size?: Vec3 }

export function Box(props: BoxProps) {
  return solid(props, "box", () => props.size ?? [1, 1, 1]);
}

export interface SphereProps extends SolidProps { radius?: number }

export function Sphere(props: SphereProps) {
  return solid(props, "sphere", () => {
    const d = (props.radius ?? 0.5) * 2;
    return [d, d, d];
  });
}

export interface MeshData {
  /** Without indices each group of three vertices forms one triangle. */
  positions: readonly Vec3[];
  indices?: readonly number[];
  normals?: readonly Vec3[];
  uvs?: readonly Vec2[];
}

export interface MeshProps extends SolidProps, MeshData {}

export interface LineProps extends ObjectProps {
  points: readonly Vec3[];
  /** Diameter in local scene units, before applying scale. */
  width?: number;
  closed?: boolean;
  color?: string;
  opacity?: number;
}

type GeometryData =
  | { kind: "text"; text: string; height: number; depth: number }
  | ({ kind: "mesh" } & MeshData)
  | { kind: "line"; points: readonly Vec3[]; width: number; closed: boolean };

function sameGeometry(a: GeometryData, b: GeometryData) {
  if (a === b) return true;
  if (a.kind === "text" && b.kind === "text") {
    return a.text === b.text && a.height === b.height && a.depth === b.depth;
  }
  if (a.kind === "mesh" && b.kind === "mesh") {
    return a.positions === b.positions && a.indices === b.indices && a.uvs === b.uvs && a.normals === b.normals;
  }
  return a.kind === "line" && b.kind === "line" && a.points === b.points && a.width === b.width && a.closed === b.closed;
}

function meshData(props: MeshData): GeometryData {
  return { kind: "mesh", positions: props.positions, indices: props.indices, normals: props.normals, uvs: props.uvs };
}

export interface Text3DProps extends SolidProps {
  text: string;
  height?: number;
  depth?: number;
}

export function Text3D(props: Text3DProps) {
  return geometry(props, () => ({
    kind: "text", text: props.text, height: props.height ?? 1, depth: props.depth ?? 0.1,
  }));
}

export function Mesh(props: MeshProps) {
  return geometry(props, () => meshData(props));
}

function geometry(props: SolidProps, read: () => GeometryData) {
  const material = useMaterial(props, true);
  const data = computed(read);
  registerNode((id, parent) => ({
    type: "geometry", id, local: local(props, parent), data: data(),
    surface: material.surface(), material: paint(material(), props.color),
  }), props);
  return <Material.Provider value={material.attach}>{props.children}</Material.Provider>;
}

export function Line(props: LineProps) {
  const data = computed((): GeometryData => ({
    kind: "line", points: props.points, width: props.width ?? 0.03, closed: props.closed ?? false,
  }));
  registerNode((id, parent) => ({
    type: "geometry", id, local: local(props, parent), data: data(),
    material: paint({ color: props.color, opacity: props.opacity, unlit: true }),
  }), props);
  return null;
}

export interface EnvironmentMapProps {
  /** 2:1 equirectangular .hdr, .png or .jpg in assets. */
  src: string;
  intensity?: number;
  /** Y rotation in radians. */
  rotation?: number;
  /** Zero leaves the canvas background unchanged. */
  brightness?: number;
}

export function EnvironmentMap(props: EnvironmentMapProps) {
  registerNode(() => ({
    type: "panorama", spec: {
      src: props.src, intensity: props.intensity ?? 800, rotation: props.rotation ?? 0,
      brightness: props.brightness ?? 0,
    },
  }));
  return null;
}

interface Anchor { id: number; position: Vec3; parent?: number; occlude: boolean; lod?: Vec3 }
interface Projection {
  size: Vec2;
  matrix: number[];
  inverse: number[];
  labels: Record<string, Vec3>;
}

function transformPoint(m: number[], [x,y,z]: Vec3): Vec3 | null {
  const row = (i: number) => x*m[i] + y*m[i+4] + z*m[i+8] + m[i+12];
  const w = row(3);
  if (!(w > 0)) return null;
  const p: Vec3 = [row(0)/w, row(1)/w, row(2)/w];
  return p.every(Number.isFinite) ? p : null;
}

// Logical canvas coordinates and Bevy's reverse-Z depth, not physical window pixels.
function project(view: Projection | null, point: Vec3): Vec3 | null {
  if (!view) return null;
  const p = transformPoint(view.matrix, point);
  if (!p || Math.abs(p[0]) > 1 || Math.abs(p[1]) > 1 || p[2] < 0 || p[2] > 1) return null;
  return [(1+p[0])*view.size[0]/2, (1-p[1])*view.size[1]/2, p[2]];
}
function unproject(view: Projection | null, [x,y,z]: Vec3): Vec3 | null {
  if (!view || !(z > 0 && z <= 1)) return null;
  return transformPoint(view.inverse, [2*x/view.size[0]-1, 1-2*y/view.size[1], z]);
}

function createOverlay() {
  const view = signal<Projection | null>(null);
  const entries = signal<(() => Anchor)[]>([]);
  let next = 0;
  function attach(props: Html3DProps, lod?: () => Vec3) {
    const id = ++next, parent = Parent();
    const entry = () => ({ id, parent, position: props.position, occlude: props.occlude ?? false, lod:lod?.() });
    entries.update(list => [...list, entry]);
    cleanup(() => entries.update(list => list.filter(e => e !== entry)));
    return () => view()?.labels[String(id)];
  }
  return { view, attach, points: computed(() => entries().map(e => e())) };
}
const Overlay = context<ReturnType<typeof createOverlay> | undefined>(undefined);

export interface Html3DProps {
  position: Vec3;
  offset?: Vec2;
  occlude?: boolean;
  distanceFactor?: number;
  interactive?: boolean;
  children?: JSX.Element;
}
export function Html3D(props: Html3DProps) {
  const overlay = Overlay();
  if (!overlay) throw new Error("Html3D must be mounted inside Canvas3D");
  const point = overlay.attach(props);
  function style() {
    const p = point();
    const [x,y] = props.offset ?? [0,0];
    const scale = p && props.distanceFactor ? Math.max(0.25, Math.min(4, props.distanceFactor/p[2])) : 1;
    return { position: "absolute" as const, left: (p?.[0] ?? 0)+x, top: (p?.[1] ?? 0)+y,
      display: p ? "flex" as const : "none" as const,
      transform: "translate(-50%, -50%) scale(" + scale.toFixed(3) + ")",
      pointerEvents: props.interactive ? "auto" as const : "none" as const };
  }
  return <View style={style()}>{props.children}</View>;
}
export interface Label3DProps extends Html3DProps { text: string }
export function Label3D(props: Label3DProps) {
  return <Html3D position={props.position} offset={props.offset} occlude={props.occlude} distanceFactor={props.distanceFactor}>
    <View class="bg-card border border-border rounded-lg px-3 py-1">
      <Text class="text-sm font-medium text-card-foreground">{props.text}</Text>
    </View>
  </Html3D>;
}
export interface Marker3DProps extends ObjectProps { color?: string; radius?: number }
export function Marker3D(props: Marker3DProps) {
  return <Sphere objectRef={props.objectRef} id={props.id} position={props.position} radius={props.radius ?? 0.08}
    scale={props.scale} rotation={props.rotation} material={{color:props.color ?? "#FF563D", unlit:true}}
    onClick={props.onClick} onPointerEnter={props.onPointerEnter} onPointerLeave={props.onPointerLeave} onPointerMove={props.onPointerMove}
    onPointerDown={props.onPointerDown} onPointerUp={props.onPointerUp} onDoubleClick={props.onDoubleClick}
    onWheel={props.onWheel} onContextMenu={props.onContextMenu} onDragStart={props.onDragStart}
    onDrag={props.onDrag} onDragEnd={props.onDragEnd} />;
}

export interface DistanceMeasureProps { start: Vec3; end: Vec3; unit?: "m"|"cm"|"mm"; color?: string }
export interface AngleMeasureProps { start: Vec3; vertex: Vec3; end: Vec3; color?: string }
function delta(a: Vec3,b: Vec3): Vec3 { return [a[0]-b[0],a[1]-b[1],a[2]-b[2]]; }
export function DistanceMeasure(props: DistanceMeasureProps) {
  const d = () => Math.hypot(...delta(props.start, props.end));
  const center = (): Vec3 => [(props.start[0]+props.end[0])/2,(props.start[1]+props.end[1])/2,(props.start[2]+props.end[2])/2];
  const label = () => (d()*({m:1,cm:100,mm:1000}[props.unit ?? "m"])).toFixed(2) + " " + (props.unit ?? "m");
  return <>
    <If when={d()>0}><Line points={[props.start,props.end]} width={0.018} color={props.color ?? "#60DCFF"} /></If>
    <Label3D position={center()} offset={[0,-18]} text={label()} />
  </>;
}
export function AngleMeasure(props: AngleMeasureProps) {
  const a = () => delta(props.start,props.vertex), b = () => delta(props.end,props.vertex);
  function label() {
    const u = a(), v = b(), n = Math.hypot(...u)*Math.hypot(...v);
    if (!n) return "Undefined angle";
    const dot = (u[0]*v[0]+u[1]*v[1]+u[2]*v[2])/n;
    return (Math.acos(Math.min(1, Math.max(-1, dot)))*180/Math.PI).toFixed(1)+"°";
  }
  return <>
    <If when={Math.hypot(...a())>0}><Line points={[props.start,props.vertex]} width={0.018} color={props.color ?? "#FFBE66"} /></If>
    <If when={Math.hypot(...b())>0}><Line points={[props.vertex,props.end]} width={0.018} color={props.color ?? "#FFBE66"} /></If>
    <Label3D position={props.vertex} offset={[26,-20]} text={label()} />
  </>;
}

export type TransformMode = "translate" | "rotate" | "scale";
export interface TransformValue { position: Vec3; rotation: Vec3; scale: Vec3 }
export interface TransformControlsProps {
  value: TransformValue;
  mode: TransformMode;
  /** Step in local units, radians or scale units. Zero disables snapping. */
  snap?: number;
  size?: number;
  onChange: (next: TransformValue) => void;
  onCommit?: (next: TransformValue) => void;
  onDragging?: (active: boolean) => void;
}

export function adjustTransform(base: TransformValue, mode: TransformMode, axis: 0|1|2, delta: number, snap = 0): TransformValue {
  const key = mode === "translate" ? "position" : mode === "rotate" ? "rotation" : "scale";
  const vector: [number, number, number] = [...base[key]];
  let v = vector[axis] + delta;
  if (!Number.isFinite(v) || !Number.isFinite(snap) || snap < 0) throw new Error("Invalid transform value or snap step");
  if (snap > 0) v = Math.round(v/snap)*snap;
  const limit = key === "scale" ? 1000 : 10000;
  vector[axis] = Math.max(key === "scale" ? 0.001 : -limit, Math.min(limit,v));
  return {...base, [key]: vector};
}

export function TransformControls(props: TransformControlsProps) {
  return <>
    <AxisHandle controls={props} axis={0} />
    <AxisHandle controls={props} axis={1} />
    <AxisHandle controls={props} axis={2} />
  </>;
}

function AxisHandle(props: { controls: TransformControlsProps; axis: 0|1|2 }) {
  const c = props.controls, i = props.axis, name = ["X","Y","Z"][i];
  const x = new AnimatedValue(0), y = new AnimatedValue(0);
  const tip = (): Vec3 => {
    const p: [number,number,number] = [...c.value.position];
    p[i] += c.size ?? 1.2;
    return p;
  };
  const overlay = Overlay()!;
  const a = overlay.attach({ get position() { return c.value.position; } });
  const b = overlay.attach({ get position() { return tip(); } });
  // A view-aligned axis projects onto the object itself and would steal its drag.
  const visible = computed(() => {
    const p = a(), q = b();
    return !p || !q || Math.hypot(q[0] - p[0], q[1] - p[1]) >= 8;
  });
  let active: { value: TransformValue; mode: TransformMode; snap: number; dx: number; dy: number; timer: number } | undefined;
  function change(dx: number, dy: number) {
    const drag = active!;
    return adjustTransform(drag.value,drag.mode,i,dx*drag.dx + dy*drag.dy,drag.snap);
  }
  function start() {
    const p = a(), q = b();
    if (!p || !q || active) return;
    const u = q[0]-p[0], v = q[1]-p[1], length = Math.hypot(u,v);
    const factor = c.mode === "translate" ? (c.size ?? 1.2)/Math.max(length,24) : c.mode === "rotate" ? Math.PI/180 : 0.01;
    const drag = active = { value:c.value, mode:c.mode, snap:c.snap ?? 0,
      dx: length < 8 ? factor : factor*u/length, dy: length < 8 ? 0 : factor*v/length, timer:0 };
    c.onDragging?.(true);
    let reading = false;
    drag.timer = setInterval(async () => {
      if (reading) return;
      reading = true;
      try {
        const [u,v] = await Promise.all([x.getValue(),y.getValue()]);
        if (active === drag) c.onChange(change(u,v));
      } finally { reading = false; }
    },32);
  }
  function stop() {
    if (!active) return;
    clearInterval(active.timer);
    active = undefined;
    c.onDragging?.(false);
  }
  cleanup(stop);
  return <If when={visible()}>
    <Line points={[c.value.position,tip()]} color={["#FF6854","#44D289","#619AFF"][i]} width={0.035} />
    <Html3D position={tip()} interactive>
      <View testID={"axis-"+name} class="bg-card rounded-full items-center justify-center w-9 h-9 border border-border hover:bg-muted active:opacity-70"
        pan={{x,y}} onPanStart={start} onPanEnd={e => {
          if (!active) return;
          const next = e.cancelled ? active.value : change(e.translation.x,e.translation.y);
          stop(); x.set(0); y.set(0);
          c.onChange(next);
          if (!e.cancelled) c.onCommit?.(next);
        }}>
        <Text class="text-card-foreground font-semibold">{name}</Text>
      </View>
    </Html3D>
  </If>;
}

export interface SceneBudgetProps { instances?: number; models?: number; vertices?: number; textures?: number }
export function SceneBudget(props: SceneBudgetProps) {
  registerNode(() => ({ type:"budget", spec:{ instances:props.instances, models:props.models,
    vertices:props.vertices, textures:props.textures } }));
  return null;
}

export interface LODProps {
  position: Vec3;
  radius: number;
  distance: number;
  maxDistance?: number;
  near: () => JSX.Element;
  far?: () => JSX.Element;
}
/** Only instantiate the active subtree. Model loading and disposal use the existing asset lifecycle. */
export function LOD(props: LODProps) {
  const overlay = Overlay();
  if (!overlay) throw new Error("LOD must be mounted inside Canvas3D");
  const state = overlay.attach(props, () => [props.radius,props.distance,props.maxDistance ?? 100000]);
  const level = computed(() => state()?.[0] ?? 0);
  return <Group position={props.position}>
    <If when={level() === 1}>{props.near()}</If>
    <If when={level() === 2}>{props.far?.()}</If>
  </Group>;
}

export { importScene, exportScene, createSceneHistory, type SceneDocument, type SceneObject } from "./document";
import type { SceneDocument } from "./document";

export function SceneObjects(props: { document: SceneDocument; select?: (id:string)=>void }) {
  return <>
    <Camera3D position={props.document.camera} />
    <Each of={props.document.objects}>{obj => (
      <>
        <If when={obj().kind === "model"}>
          <GLTFModel id={obj().id} src={(obj() as {src:string}).src}
            position={obj().position} rotation={obj().rotation} scale={obj().scale}
            onClick={e=>props.select?.(e.id)} />
        </If>
        <If when={obj().kind === "box"}>
          <Box id={obj().id} color={(obj() as {color:string}).color}
            position={obj().position} rotation={obj().rotation} scale={obj().scale}
            onClick={e=>props.select?.(e.id)} />
        </If>
        <If when={obj().kind === "sphere"}>
          <Sphere id={obj().id} color={(obj() as {color:string}).color}
            position={obj().position} rotation={obj().rotation} scale={obj().scale}
            onClick={e=>props.select?.(e.id)} />
        </If>
      </>
    )}</Each>
  </>;
}

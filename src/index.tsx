import { cleanup, context, gpuView, signal, type JSX, type MouseEvent, type PressEvent, type WheelEvent } from "nsh";
import "nsh-bevy-native";

export type Vec3 = readonly [number, number, number];
export interface FrameInfo {
  width: number;
  height: number;
  /** Number of primitives and GLTFModel instances, excluding groups. */
  count: number;
  backend: string;
}

export interface TransformProps {
  position?: Vec3;
  /** Local XYZ Euler angles in radians. */
  rotation?: Vec3;
  scale?: number | Vec3;
}

interface Local {
  parent?: number;
  position: Vec3;
  rotation: Vec3;
  scale: Vec3;
}

function local(props: TransformProps, parent?: number): Local {
  const s = props.scale ?? 1;
  return { parent, position: props.position ?? [0, 0, 0], rotation: props.rotation ?? [0, 0, 0],
    scale: typeof s === "number" ? [s, s, s] : s };
}

type Node =
  | { type: "camera"; position: Vec3 }
  | { type: "light"; position: Vec3; illuminance: number }
  | { type: "group"; id: number; local: Local }
  | { type: "model"; id: number; local: Local; source: { src: string; scene?: number } }
  | { type: "solid"; id: number; local: Local; shape: "box" | "sphere"; size: Vec3; material: StandardMaterialProps };

type Reader = () => Node;
type Register = (read: (id: number, parent?: number) => Node, props?: ObjectProps) => number;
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
  if (!attach) throw new Error("OrbitControls 必须位于 Canvas3D 内");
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
    if (controls()) throw new Error("同一画布仅支持一个 OrbitControls");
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
  return { attach, view, move, wheel, clear };
}

export interface PointerEvent3D {
  /** The leaf object and the object handling this event, respectively. */
  id: string;
  currentTargetId: string;
  nodeName?: string;
  position: Vec3;
  /** World-space distance from the camera. */
  distance: number;
  stopPropagation(): void;
}

type Handler = (event: PointerEvent3D) => void;
export interface ObjectProps extends TransformProps {
  id?: string;
  onClick?: Handler;
  onPointerEnter?: Handler;
  onPointerLeave?: Handler;
  onPointerMove?: Handler;
}

interface Request { seq: number; x: number; y: number }
interface Hit { id: number; nodeName: string | null; position: Vec3; distance: number }
interface Pick { seq: number; kind: "hover" | "click"; hit: Hit | null }

function createPointer(canvas: Canvas3DProps) {
  const nodes = new Map<number, { props: ObjectProps; parent?: number }>();
  const hover = signal<Request | null>(null);
  const click = signal<Request | null>(null);
  let hoverListeners = 0;
  let clickListeners = 0;
  let previous: Hit | null = null;
  let seq = 0;
  let canceled = 0;
  let start: PressEvent["position"] | undefined;
  let dragged = false;

  function path(hit: Hit | null) {
    const result: number[] = [];
    for (let id = hit?.id; id !== undefined; id = nodes.get(id)?.parent) result.push(id);
    return result;
  }
  const label = (id: number) => nodes.get(id)?.props.id ?? String(id);
  function dispatch(key: "onClick" | "onPointerEnter" | "onPointerLeave" | "onPointerMove",
                    hit: Hit, ids: number[]) {
    let stopped = false;
    const id = label(hit.id);
    for (const current of ids) {
      nodes.get(current)?.props[key]?.({
        id, currentTargetId: label(current), nodeName: hit.nodeName ?? undefined,
        position: hit.position, distance: hit.distance, stopPropagation() { stopped = true; },
      });
      if (stopped) break;
    }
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
      if (hit) dispatch("onClick", hit, path(hit));
      else canvas.onPointerMissed?.();
    } else if (seq > canceled) {
      transition(hit);
      if (hit) dispatch("onPointerMove", hit, path(hit));
    }
  }
  function leave() {
    canceled = seq;
    transition(null);
  }
  function move(e: MouseEvent) {
    const { x, y } = e.position;
    if (e.pressedButton) {
      if (!dragged && start && Math.hypot(x - start.x, y - start.y) > 4) {
        dragged = true;
        leave();
      }
      return;
    }
    if (hoverListeners) hover.set({ x, y, seq: ++seq });
  }
  function down(e: PressEvent) {
    start = e.position;
    dragged = false;
  }
  function press(e: PressEvent) {
    if (!dragged && e.position && (clickListeners || canvas.onPointerMissed)) {
      click.set({ ...e.position, seq: ++seq });
    }
  }
  function attach(id: number, props: ObjectProps, parent?: number) {
    // A static scene without pointer listeners should stay idle on mouse moves.
    const tracksHover = "onPointerMove" in props || "onPointerEnter" in props || "onPointerLeave" in props;
    const tracksClicks = "onClick" in props;
    if (tracksHover) hoverListeners++;
    if (tracksClicks) clickListeners++;
    nodes.set(id, { props, parent });
    cleanup(() => {
      if (tracksHover) hoverListeners--;
      if (tracksClicks) clickListeners--;
      if (previous?.id === id) previous = null;
      nodes.delete(id);
    });
  }
  return { attach, hover, click, picked, move, leave, down, press };
}

const Surface = gpuView<
  { scene: Node[]; orbit: ViewState | null; speed: number; reset: number; hover: Request | null; click: Request | null },
  { rendered: FrameInfo; fault: string; picked: Pick }
>("bevy.scene", { props: ["scene", "orbit", "speed", "reset", "hover", "click"], events: ["rendered", "fault", "picked"] });

export interface Canvas3DProps {
  children?: JSX.Element;
  class?: string;
  testID?: string;
  /** Radians per second around the world Y axis. Zero stops continuous rendering. */
  speed?: number;
  /** Change the counter to restore the camera and the initial orientation. */
  reset?: number;
  onRendered?: (frame: FrameInfo) => void;
  onPointerMissed?: () => void;
  onFault?: (message: string) => void;
}

export function Canvas3D(props: Canvas3DProps) {
  const readers = signal<Reader[]>([]);
  const orbit = createOrbit(() => props.reset ?? 0);
  const pointer = createPointer(props);
  let nextId = 0;
  const register: Register = (read, object) => {
    const id = ++nextId;
    const parent = Parent();
    if (object) pointer.attach(id, object, parent);
    const reader = () => read(id, parent);
    readers.update((current) => [...current, reader]);
    cleanup(() => readers.update((current) => current.filter((r) => r !== reader)));
    return id;
  };

  return (
    <Scene.Provider value={register}>
      <Controls.Provider value={orbit.attach}>{props.children}</Controls.Provider>
      <Surface
        testID={props.testID}
        class={props.class ?? "flex-1"}
        scene={readers().map((read) => read())}
        orbit={orbit.view()}
        hover={pointer.hover()}
        click={pointer.click()}
        onPicked={pointer.picked}
        onPressDown={pointer.down}
        onPress={pointer.press}
        onMouseMove={(e) => { orbit.move(e); pointer.move(e); }}
        onMouseLeave={pointer.leave}
        onMouseUp={orbit.clear}
        onWheel={orbit.wheel}
        speed={props.speed ?? 0}
        reset={props.reset ?? 0}
        onRendered={(frame) => props.onRendered?.(frame)}
        onFault={(message) => props.onFault?.(message)}
      />
    </Scene.Provider>
  );
}

function registerNode(read: Parameters<Register>[0], props?: ObjectProps) {
  const register = Scene();
  if (!register) throw new Error("3D 节点必须位于 Canvas3D 内");
  return register(read, props);
}

export function Group(props: ObjectProps & { children?: JSX.Element }) {
  const id = registerNode((id, parent) => ({ type: "group", id, local: local(props, parent) }), props);
  return <Parent.Provider value={id}>{props.children}</Parent.Provider>;
}

export interface GLTFModelProps extends ObjectProps {
  /** A .gltf or .glb path relative to the host's assets folder. */
  src: string;
  /** Zero-based scene index. Defaults to the file's default scene or its first scene. */
  scene?: number;
}

export function GLTFModel(props: GLTFModelProps) {
  registerNode((id, parent) => ({
    type: "model", id, local: local(props, parent), source: { src: props.src, scene: props.scene },
  }), props);
  return null;
}

export function Camera3D(props: { position: Vec3 }) {
  registerNode(() => ({ type: "camera", position: props.position }));
  return null;
}

export function DirectionalLight(props: { position: Vec3; illuminance?: number }) {
  registerNode(() => ({
    type: "light", position: props.position, illuminance: props.illuminance ?? 3100,
  }));
  return null;
}

export interface StandardMaterialProps {
  color?: string;
  metalness?: number;
  roughness?: number;
  opacity?: number;
  emissive?: string;
}

export interface SolidProps extends ObjectProps {
  color?: string;
  material?: StandardMaterialProps;
  children?: JSX.Element;
}

const Material = context<((props: StandardMaterialProps) => void) | undefined>(undefined);

export function StandardMaterial(props: StandardMaterialProps) {
  const attach = Material();
  if (!attach) throw new Error("StandardMaterial 必须位于 Box 或 Sphere 内");
  attach(props);
  return null;
}

function solid(props: SolidProps, shape: "box" | "sphere", size: () => Vec3) {
  const child = signal<StandardMaterialProps | undefined>(undefined);
  function attach(material: StandardMaterialProps) {
    if (child() || props.material) throw new Error("每个几何体仅支持一个材质");
    child.set(material);
    cleanup(() => child.set(undefined));
  }
  registerNode((id, parent) => {
    const m = child() ?? props.material;
    return { type: "solid", id, shape, local: local(props, parent), size: size(),
      material: {
        color: m?.color ?? props.color ?? "#FFFFFF", metalness: m?.metalness ?? 0,
        roughness: m?.roughness ?? 0.55, opacity: m?.opacity ?? 1,
        emissive: m ? m.emissive ?? "#000000" : undefined,
      },
    };
  }, props);
  return <Material.Provider value={attach}>{props.children}</Material.Provider>;
}

export function Box(props: SolidProps & { size?: Vec3 }) {
  return solid(props, "box", () => props.size ?? [1, 1, 1]);
}

export function Sphere(props: SolidProps & { radius?: number }) {
  return solid(props, "sphere", () => {
    const d = (props.radius ?? 0.5) * 2;
    return [d, d, d];
  });
}

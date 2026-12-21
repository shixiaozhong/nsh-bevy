import { cleanup, context, gpuView, signal, type JSX, type MouseEvent, type WheelEvent } from "nsh";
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
  | { type: "solid"; id: number; local: Local; shape: "box" | "sphere"; size: Vec3; color: string };

type Reader = () => Node;
type Register = (read: (id: number, parent?: number) => Node) => number;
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

const Surface = gpuView<
  { scene: Node[]; orbit: ViewState | null; speed: number; reset: number },
  { rendered: FrameInfo; fault: string }
>("bevy.scene", { props: ["scene", "orbit", "speed", "reset"], events: ["rendered", "fault"] });

export interface Canvas3DProps {
  children?: JSX.Element;
  class?: string;
  testID?: string;
  /** Radians per second around the world Y axis. Zero stops continuous rendering. */
  speed?: number;
  /** Change the counter to restore the camera and the initial orientation. */
  reset?: number;
  onRendered?: (frame: FrameInfo) => void;
  onFault?: (message: string) => void;
}

export function Canvas3D(props: Canvas3DProps) {
  const readers = signal<Reader[]>([]);
  const orbit = createOrbit(() => props.reset ?? 0);
  let nextId = 0;
  const register: Register = (read) => {
    const id = ++nextId;
    const parent = Parent();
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
        onMouseMove={orbit.move}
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

function registerNode(read: Parameters<Register>[0]) {
  const register = Scene();
  if (!register) throw new Error("3D 节点必须位于 Canvas3D 内");
  return register(read);
}

export function Group(props: TransformProps & { children?: JSX.Element }) {
  const id = registerNode((id, parent) => ({ type: "group", id, local: local(props, parent) }));
  return <Parent.Provider value={id}>{props.children}</Parent.Provider>;
}

export interface GLTFModelProps extends TransformProps {
  /** A .gltf or .glb path relative to the host's assets folder. */
  src: string;
  /** Zero-based scene index. Defaults to the file's default scene or its first scene. */
  scene?: number;
}

export function GLTFModel(props: GLTFModelProps) {
  registerNode((id, parent) => ({
    type: "model", id, local: local(props, parent), source: { src: props.src, scene: props.scene },
  }));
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

export interface SolidProps extends TransformProps { color: string }

export function Box(props: SolidProps & { size?: Vec3 }) {
  registerNode((id, parent) => ({
    type: "solid", id, shape: "box", color: props.color,
    local: local(props, parent), size: props.size ?? [1, 1, 1],
  }));
  return null;
}

export function Sphere(props: SolidProps & { radius?: number }) {
  registerNode((id, parent) => {
    const d = (props.radius ?? 0.5) * 2;
    return { type: "solid", id, shape: "sphere", color: props.color,
      local: local(props, parent), size: [d, d, d] };
  });
  return null;
}

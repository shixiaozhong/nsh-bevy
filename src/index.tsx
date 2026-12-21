import { cleanup, context, gpuView, signal, type JSX } from "nsh";
import "nsh-bevy-native";

export type Vec3 = readonly [number, number, number];
export interface FrameInfo {
  width: number;
  height: number;
  count: number;
  backend: string;
}

type Node =
  | { type: "camera"; position: Vec3 }
  | { type: "light"; position: Vec3; illuminance: number }
  | { type: "solid"; id: number; shape: "box" | "sphere"; position: Vec3; size: Vec3; color: string };

type Reader = () => Node;
type Register = (read: (id: number) => Node) => void;
const Scene = context<Register | undefined>(undefined);

const Surface = gpuView<
  { scene: Node[]; speed: number; reset: number },
  { rendered: FrameInfo; fault: string }
>("bevy.scene", { props: ["scene", "speed", "reset"], events: ["rendered", "fault"] });

export interface Canvas3DProps {
  children?: JSX.Element;
  class?: string;
  /** Radians per second around the world Y axis. Zero stops continuous rendering. */
  speed?: number;
  /** Change the counter to restore the initial orientation. */
  reset?: number;
  onRendered?: (frame: FrameInfo) => void;
  onFault?: (message: string) => void;
}

export function Canvas3D(props: Canvas3DProps) {
  const readers = signal<Reader[]>([]);
  let nextId = 0;
  const register: Register = (read) => {
    const id = ++nextId;
    const reader = () => read(id);
    readers.update((current) => [...current, reader]);
    cleanup(() => readers.update((current) => current.filter((r) => r !== reader)));
  };

  // Each component registers a lazy reader. This binding tracks the scene's
  // props, never the frame clock. A single native view owns the render target.
  return (
    <Scene.Provider value={register}>
      {props.children}
      <Surface
        class={props.class ?? "flex-1"}
        scene={readers().map((read) => read())}
        speed={props.speed ?? 0}
        reset={props.reset ?? 0}
        onRendered={(frame) => props.onRendered?.(frame)}
        onFault={(message) => props.onFault?.(message)}
      />
    </Scene.Provider>
  );
}

function node(read: (id: number) => Node) {
  const register = Scene();
  if (!register) throw new Error("3D 节点必须位于 Canvas3D 内");
  register(read);
  return null;
}

export function Camera3D(props: { position: Vec3 }) {
  return node(() => ({ type: "camera", position: props.position }));
}

export function DirectionalLight(props: { position: Vec3; illuminance?: number }) {
  return node(() => ({
    type: "light", position: props.position, illuminance: props.illuminance ?? 3100,
  }));
}

export interface SolidProps {
  position?: Vec3;
  color: string;
}

export function Box(props: SolidProps & { size?: Vec3 }) {
  return node((id) => ({
    type: "solid", id, shape: "box", color: props.color,
    position: props.position ?? [0, 0, 0], size: props.size ?? [1, 1, 1],
  }));
}

export function Sphere(props: SolidProps & { radius?: number }) {
  return node((id) => {
    const d = (props.radius ?? 0.5) * 2;
    return { type: "solid", id, shape: "sphere", color: props.color,
      position: props.position ?? [0, 0, 0], size: [d, d, d] };
  });
}

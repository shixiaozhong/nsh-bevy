import { batch, cleanup, context, signal } from "nsh";
import type { ObjectProps, TransformProps, TransformValue } from "./index";
import type { Raycaster } from "./raycast";

export function transformValue(props: TransformProps): TransformValue {
  const s = props.scale ?? 1;
  return {
    position: props.position ?? [0, 0, 0],
    rotation: props.rotation ?? [0, 0, 0],
    scale: typeof s === "number" ? [s, s, s] : s,
  };
}

export interface Transition {
  durationMs: number;
  easing?: "linear" | "cubicInOut";
}

/** A mounted object's local target. Native intermediate poses stay in Bevy. */
export interface ObjectHandle {
  getTransform(): TransformValue;
  setTransform(patch: TransformProps): void;
  rotateY(radians: number): void;
  animateTo(patch: TransformProps, options: Transition): void;
  reset(): void;
}

const attach = Symbol("objectRef");
export interface ObjectRef {
  readonly current: ObjectHandle | null;
  [attach](handle: ObjectHandle | null): void;
}

export function createObjectRef(): ObjectRef {
  let current: ObjectHandle | null = null;
  return {
    get current() { return current; },
    [attach](handle) {
      if (handle && current) throw new Error("An ObjectRef cannot be bound to multiple 3D objects at once");
      current = handle;
    },
  };
}

export interface SceneRuntime extends Raycaster {
  getObject(id: string): ObjectHandle | undefined;
  batch: typeof batch;
}

export interface FrameState {
  /** Seconds since the previous NSH animation frame, zero on the first frame. */
  delta: number;
  elapsed: number;
  scene: SceneRuntime;
}

type FrameCallback = (frame: FrameState) => void;
type Override = Partial<TransformValue> & { transition?: Required<Transition> };

function bindObject(props: ObjectProps) {
  const override = signal<Override | null>(null);
  let mounted = true;
  function check() {
    if (!mounted) throw new Error("3D object is unmounted");
  }
  function set(patch: TransformProps, transition?: Required<Transition>) {
    check();
    const next: Override = { ...override(), transition };
    if (patch.position !== undefined) next.position = patch.position;
    if (patch.rotation !== undefined) next.rotation = patch.rotation;
    const s = patch.scale;
    if (s !== undefined) next.scale = typeof s === "number" ? [s, s, s] : s;
    override.set(next);
  }
  function getTransform(): TransformValue {
    check();
    const value = override();
    const base = transformValue(props);
    return value ? {
      position: value.position ?? base.position,
      rotation: value.rotation ?? base.rotation,
      scale: value.scale ?? base.scale,
    } : base;
  }
  const handle: ObjectHandle = {
    getTransform,
    setTransform: patch => set(patch),
    rotateY(radians) {
      const [x, y, z] = getTransform().rotation;
      set({ rotation: [x, y + radians, z] });
    },
    animateTo(patch, { durationMs, easing = "cubicInOut" }) {
      if (!Number.isInteger(durationMs) || durationMs < 1 || durationMs > 60000)
        throw new RangeError("Tween duration must be an integer between 1 and 60000 ms");
      set(patch, { durationMs, easing });
    },
    reset() { check(); override.set(null); },
  };
  const ref = props.objectRef;
  ref?.[attach](handle);
  cleanup(() => {
    mounted = false;
    ref?.[attach](null);
  });
  return { handle, override };
}

export function createRuntime(find: (id: string) => number, rays: Raycaster) {
  const objects = new Map<number, ObjectHandle>();
  const scene: SceneRuntime = { ...rays, getObject: id => objects.get(find(id)), batch };
  const callbacks = new Set<FrameCallback>();
  let pending: number | undefined;
  let previous: number | undefined;
  let elapsed = 0;
  function tick(now: number) {
    pending = undefined;
    const delta = previous === undefined ? 0 : Math.max(0, now - previous) / 1000;
    previous = now;
    elapsed += delta;
    try {
      batch(() => {
        for (const callback of [...callbacks]) {
          if (callbacks.has(callback)) callback({ delta, elapsed, scene });
        }
      });
    } finally {
      schedule();
    }
  }
  function schedule() {
    if (callbacks.size && pending === undefined) pending = requestAnimationFrame(tick);
  }
  function subscribe(callback: FrameCallback) {
    const listener: FrameCallback = frame => {
      try { callback(frame); }
      catch (error) { stop(); throw error; }
    };
    callbacks.add(listener);
    schedule();
    const stop = () => {
      if (!callbacks.delete(listener) || callbacks.size) return;
      cancelAnimationFrame(pending);
      pending = previous = undefined;
      elapsed = 0;
    };
    cleanup(stop);
    return stop;
  }
  function bind(id: number, props: ObjectProps) {
    const { handle, override } = bindObject(props);
    objects.set(id, handle);
    cleanup(() => objects.delete(id));
    return override;
  }
  return { scene, subscribe, bind };
}

export const Runtime = context<ReturnType<typeof createRuntime> | undefined>(undefined);

function runtime() {
  const value = Runtime();
  if (!value) throw new Error("Scene runtime hooks must be used inside Canvas3D");
  return value;
}

export function useScene(): SceneRuntime {
  return runtime().scene;
}

/** Subscribe during component setup. Unmount also stops the subscription. */
export function useFrame(callback: FrameCallback): () => void {
  return runtime().subscribe(callback);
}

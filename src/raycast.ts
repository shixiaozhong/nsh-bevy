import { cleanup, signal } from "nsh";
import type { Vec2, Vec3 } from "./index";

export type RayInput = Vec2 | { origin: Vec3; direction: Vec3 };
export interface RayHit {
  id: string;
  nodeName?: string;
  instanceIndex?: number;
  position: Vec3;
  normal: Vec3;
  uv?: Vec2;
  distance: number;
}
export interface Raycaster {
  raycast(ray: RayInput): Promise<RayHit | null>;
  raycastAll(ray: RayInput): Promise<RayHit[]>;
}

export interface Hit {
  id: number;
  nodeName: string | null;
  instanceIndex: number | null;
  position: Vec3;
  normal: Vec3;
  uv: Vec2 | null;
  distance: number;
}
export type RayRequest = { seq: number; ray: RayInput; all: boolean };
export type RayResult = { seq: number; hits: Hit[] };

export function publicHit(hit: Hit, id: string): RayHit {
  return { ...hit, id, nodeName: hit.nodeName ?? undefined,
    instanceIndex: hit.instanceIndex ?? undefined, uv: hit.uv ?? undefined };
}

export function createRaycaster(label: (id: number) => string | undefined) {
  const requests = signal<RayRequest[]>([]);
  const pending = new Map<number, {
    request: RayRequest;
    resolve: (hits: Hit[]) => void;
    reject: (reason: Error) => void;
  }>();
  let seq = 0;
  let closed = false;
  function fail(message: string) {
    for (const entry of pending.values()) entry.reject(new Error(message));
    pending.clear();
  }
  cleanup(() => { closed = true; fail("Canvas unmounted"); });
  function query(ray: RayInput, all = false): Promise<Hit[]> {
    return new Promise((resolve, reject) => {
      if (closed) throw new Error("Canvas unmounted");
      if (pending.size >= 128) throw new RangeError("At most 128 concurrent raycasts per canvas");
      const finite = (v: readonly number[]) => v.every(n => Number.isFinite(Math.fround(n)));
      const magnitude = "origin" in ray ? Math.fround(Math.hypot(...ray.direction)) : 1;
      if (!magnitude || !Number.isFinite(magnitude) ||
          ("origin" in ray ? !finite(ray.origin) || !finite(ray.direction) : !finite(ray)))
        throw new RangeError("Ray coordinates must be finite and direction must be non-zero");
      const request = { seq: ++seq, ray, all };
      pending.set(seq, { request, resolve, reject });
      // NSH may coalesce property writes. Keep unacknowledged requests until
      // their sequence returns, even when more queries arrive in the same frame.
      requests.set(Array.from(pending.values(), entry => entry.request));
    });
  }
  function receive(results: RayResult[]) {
    for (const { seq, hits } of results) {
      const entry = pending.get(seq);
      if (!entry) continue;
      pending.delete(seq);
      entry.resolve(hits.filter(h => label(h.id) !== undefined));
    }
  }
  async function cast(ray: RayInput, all: boolean) {
    return (await query(ray, all)).flatMap(h => {
      const id = label(h.id);
      return id === undefined ? [] : [publicHit(h, id)];
    });
  }
  const api: Raycaster = {
    raycast: async ray => (await cast(ray, false))[0] ?? null,
    raycastAll: ray => cast(ray, true),
  };
  return { api, requests, receive, query, fail };
}

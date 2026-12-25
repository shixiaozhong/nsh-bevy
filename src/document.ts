import { computed, signal } from "nsh";
import type { TransformValue, Vec3 } from "./index";

export type SceneObject = TransformValue & { id: string } & (
  | { kind: "box" | "sphere"; color: string }
  | { kind: "model"; src: string }
);
export interface SceneDocument {
  camera: Vec3;
  objects: readonly SceneObject[];
}

function fields(value: unknown, keys: string[]): asserts value is Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)
    || Object.keys(value).length !== keys.length || !keys.every(k => Object.hasOwn(value,k))) {
    throw new Error("Missing or unsupported scene fields");
  }
}
function vector(value: unknown, scale = false): Vec3 {
  if (!Array.isArray(value) || value.length !== 3 || !value.every(n =>
    typeof n === "number" && Number.isFinite(n) && Math.abs(n) <= (scale ? 1000 : 10000)
    && (!scale || n >= 0.001))) throw new Error("Invalid scene position or scale");
  return [value[0],value[1],value[2]];
}

/** A portable subset of declarations. No live entities, callbacks or device handles. */
export function importScene(text: string): SceneDocument {
  if (text.length > 512000) throw new Error("Scene JSON is too large");
  const root: unknown = JSON.parse(text);
  fields(root,["camera","objects"]);
  const camera = vector(root.camera);
  const d = Math.hypot(...camera);
  if (d < 0.1 || d > 1000 || Math.hypot(camera[0],camera[2]) < 0.001) throw new Error("Invalid scene camera");
  if (!Array.isArray(root.objects) || root.objects.length > 512) throw new Error("At most 512 objects can be saved");
  const seen = new Set<string>();
  const objects = root.objects.map((o:unknown):SceneObject => {
    const kind = (o as {kind?:unknown} | null)?.kind;
    fields(o,["id","kind","position","rotation","scale",kind==="model"?"src":"color"]);
    const id=o.id;
    if (typeof id!=="string" || !id.trim() || id.length>128 || seen.has(id)) throw new Error("Invalid or duplicate object ID");
    seen.add(id);
    const base = {id,position:vector(o.position),rotation:vector(o.rotation),scale:vector(o.scale,true)};
    if (kind==="model") {
      const src=o.src;
      if (typeof src!=="string") throw new Error("Invalid model path");
      const clean=src.startsWith("asset:/") ? src.slice("asset:/".length).replace(/^\/+/, "") : src;
      if (clean.length>512 || !/\.(gltf|glb)$/.test(clean) ||
        /[:#?\\\0]/.test(clean) || clean.split("/").some(p=>!p || /[ .]$/.test(p))) throw new Error("Invalid model path");
      return {...base,kind,src};
    }
    if ((kind!=="box" && kind!=="sphere") || typeof o.color!=="string" || !/^#[\da-fA-F]{6}$/.test(o.color))
      throw new Error("Invalid object kind or color");
    return {...base,kind,color:o.color};
  });
  return {camera,objects};
}

export function exportScene(doc: SceneDocument): string {
  return JSON.stringify(importScene(JSON.stringify(doc)));
}

/** Each commit stores one validated JSON snapshot. Drag previews stay outside this history. */
export function createSceneHistory(initial: SceneDocument, limit=50) {
  if (!Number.isInteger(limit) || limit<1 || limit>200) throw new Error("History limit must be between 1 and 200");
  const state = signal({entries:[exportScene(initial)],cursor:0});
  const json = () => state().entries[state().cursor];
  function commit(doc: SceneDocument) {
    const next=exportScene(doc);
    if(next===json()) return;
    const {entries,cursor}=state();
    const list=[...entries.slice(0,cursor+1),next].slice(-limit-1);
    state.set({entries:list,cursor:list.length-1});
  }
  function step(delta:number) {
    const {entries,cursor}=state();
    if (cursor+delta<0 || cursor+delta>=entries.length) return false;
    state.set({entries,cursor:cursor+delta});
    return true;
  }
  return { current:computed(()=>importScene(json())), exportJSON:json, importJSON:(s:string)=>commit(importScene(s)),
    canUndo:()=>state().cursor>0, canRedo:()=>state().cursor+1<state().entries.length, commit,
    undo:()=>step(-1), redo:()=>step(1) };
}

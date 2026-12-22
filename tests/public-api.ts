// Compiled with the root tsconfig after nsh check has generated the host types.
import {
  type NativeComponentProps, type ShaderMaterialProps, type PostProcessProps, type RenderTextureProps,
  type PhysicsProps, type RigidBodyProps, type ParticleEmitterProps, type Text3DProps, type SceneObjectInfo,
  type AssetResource, type InstanceUpdate, type MeshData, useTexture, useGLTF,
  type ClippingPlane, type CameraEffects, type SceneBudgetProps, type SceneDocument,
  type Html3DProps, type TransformControlsProps, type AngleMeasureProps, type DistanceMeasureProps,
  adjustTransform, createSceneHistory, importScene, exportScene,
  type MeshProps, type LineProps, type EnvironmentMapProps, type Vec2, type StandardMaterialProps,
  type RendererState, type Benchmark, type PerformanceStats, type AnimationProps, type AxesProps, type BoxProps, type Camera3DProps,
  type Canvas3DProps, type DirectionalLightProps, type GLTFModelProps, type GridProps,
  type GroundProps, type GroupProps, type InstancesProps, type ModelInfo,
  type PointLightProps, type SphereProps, type SpotLightProps, type Vec3,
  type AmbientLightProps, type CameraController, type PointerEvent3D,
  createCameraController, createObjectRef, useScene, useFrame, type ObjectHandle,
} from "../src/index";

const eye = [4, 5, 6] as const satisfies Vec3;
export const physics: PhysicsProps = { gravity: [0, -5, 0], paused: true };
export const body: RigidBodyProps = { type: "fixed", size: eye, angularVelocity: eye };
export const emitter: ParticleEmitterProps = { loop: true, count: 100, lifetime: 2, color: "#FFCC00" };
export const caption: Text3DProps = { text: "NSH", depth: 0.1, height: 0.6 };
// @ts-expect-error Only dynamic and fixed bodies are supported.
const invalidBody: RigidBodyProps = { type: "cloth" };
const turntable: NativeComponentProps = { name: "turntable", params: { angle: 1 }, position: eye };
const shader: ShaderMaterialProps = { name: "bands", uniforms: { frequency: 2, color: "#223344", accent: "#ffffff" } };
const post: PostProcessProps = { name: "duotone", uniforms: { strength: 0.6, light: "#ffffff", dark: "#113355" } };
const screen: RenderTextureProps = { position: eye, target: [0, 0, 0], width: 256, height: 256 };
// @ts-expect-error An extension must specify a registered name.
const missingPlugin: NativeComponentProps = { params: {} };
// @ts-expect-error An offscreen camera needs a 3D position.
const missingAxis: RenderTextureProps = { position: [0, 1] };
const shared: MeshData = { positions: [[0,0,0], [1,0,0], [0,1,0]] };
const updates: InstanceUpdate[] = [{ index: 0, rotation: eye, scale: 0.7, color: "#ffeebb" }];
const batch: InstancesProps = { positions: [eye], geometry: shared, updates, scales: [eye], rotations: [eye], colors: ["#2288ff"] };
// @ts-expect-error An override must identify a member.
const noIndex: InstanceUpdate = { position: eye };
function resources() {
  const model: AssetResource = useGLTF("pump.glb");
  const normal = useTexture("weave-normal.png", "data");
  // @ts-expect-error A glTF path is not a texture usage.
  useTexture("pump.glb", "gltf");
  return [model.src, normal.state(), model.error(), batch];
}
const rotor = createObjectRef();
const mounted = { objectRef: rotor, position: eye } satisfies GroupProps;
function drive() {
  const scene = useScene();
  const part: ObjectHandle | undefined = scene.getObject("part");
  scene.batch(() => {
    part?.animateTo({ position: eye, scale: 2 }, { durationMs: 450 });
    mounted.objectRef.current?.reset();
  });
  // @ts-expect-error Only native easing presets are accepted.
  part?.animateTo({ scale: 1 }, { durationMs: 100, easing: "unknown" });
  // @ts-expect-error Handles are managed by the node's lifecycle.
  rotor.current = null;
  return useFrame(({ delta }) => rotor.current?.rotateY(delta));
}
const camera: CameraController = createCameraController();
const orthographic = { position: eye, projection: "orthographic", height: 6, near: 0, far: 200,
  transition: { durationMs: 400 } } satisfies Camera3DProps;
const draggable: BoxProps = {
  onPointerDown(e) { e.setPointerCapture(); },
  onDrag(e) { rotor.current?.setTransform({ position: e.dragDelta }); },
  onPointerUp(e) { e.releasePointerCapture(); },
  onDoubleClick(e) { camera.focus(e.id); },
  onWheel(e) { if (e.wheelDelta) e.stopPropagation(); },
};
async function queryScene() {
  const first = await camera.raycast([125, 200]);
  const hits = await camera.raycastAll({ origin: eye, direction: [0, 0, -1] });
  const uv: Vec2 | undefined = first?.uv;
  // @ts-expect-error World rays require a direction.
  await camera.raycast({ origin: eye });
  return [hits[0]?.normal, uv];
}
const props: Canvas3DProps = {
  camera,
  onInspect: (objects: SceneObjectInfo[]) => objects.map(o => o.velocity ?? o.position),
  renderMode: "demand",
  recover: 0,
  onRendererState(info: RendererState) {
    const state: "ready" | "recovering" | "failed" | "deviceLost" = info.state;
    const generation: number = info.generation;
    void [state, generation];
  },
  benchmark: { run: 1, frames: 60, warmup: 10 } satisfies Benchmark,
  onStats(stats: PerformanceStats) {
    const optional: (number | null)[] = [stats.gpuSpanMs, stats.pickUs];
    const counters: number[] = [stats.entities, stats.meshes, stats.materials, stats.images,
      stats.models, stats.clips, stats.changedNodes, stats.positionsSent];
    void [optional, counters];
  },
  onBenchmark(report) {
    const timings: number[] = [report.run, report.frames, report.fps, report.cpuMs, report.p95Ms, report.syncMs];
    void timings;
  },
  onRendered(frame) {
    const counters: number[] = [frame.count, frame.instanceCount, frame.batchCount];
    if (counters[0] > 0) camera.fit();
  },
};
const animation = { clip: "Disassemble", playing: true, loop: false, time: 0.5, fadeMs: 350 } satisfies AnimationProps;
const model: GLTFModelProps = {
  src: "pump.glb", animation,
  onLoad(info: ModelInfo) {
    const names: string[] = info.animations;
    if (names.length) camera.focus(info.id, info.nodes[0]?.name);
  },
};
const instances: InstancesProps = {
  positions: [eye] as const, shape: "sphere",
  onClick(e: PointerEvent3D) {
    const index: number | undefined = e.instanceIndex;
    if (index === 0) e.stopPropagation();
  },
};
const componentProps: [Camera3DProps, GroupProps, BoxProps, SphereProps, GridProps,
  GroundProps, AxesProps, AmbientLightProps, DirectionalLightProps, PointLightProps, SpotLightProps] =
  [{ position: eye }, {}, { color: "#ABCDEF" }, { radius: 1 }, {}, {}, {}, {},
    { position: eye, shadows: true }, { position: eye }, { position: eye, angle: 0.8 }];

const uvs: readonly Vec2[] = [[0, 0], [1, 0], [0, 1]] as const;
const finish: StandardMaterialProps = {
  map: "color.png", normalMap: "normal.png", metallicRoughnessMap: "orm.png",
  emissiveMap: "glow.png", emissiveIntensity: 2, repeat: [3, 2], offset: [0, 0],
  clearcoat: 0.65, clearcoatRoughness: 0.2, alphaCutoff: 0.5, doubleSided: true,
};
const mesh: MeshProps = { positions: [[0,0,0], [1,0,0], [0,1,0]], indices: [0,1,2], uvs, material: finish };
const line: LineProps = { points: mesh.positions, width: 0.03, closed: true, onClick: e => camera.focus(e.id) };
const env: EnvironmentMapProps = { src: "softbox.hdr", intensity: 700, brightness: 100, rotation: Math.PI };
export const examples = { props, model, instances, componentProps, mesh, line, env };
// @ts-expect-error UV coordinates have two components.
const badUV: MeshProps = { positions: mesh.positions, uvs: [eye] };
// @ts-expect-error A path needs an ordered set of points.
const badLine: LineProps = { width: 1 };
// @ts-expect-error A panorama needs a source image.
const badEnvironment: EnvironmentMapProps = { intensity: 0 };
// @ts-expect-error Require x, y and z.
const invalidTriplet: Vec3 = [1, 2];
// @ts-expect-error A clip selector is required when playback is configured.
const missingClip: AnimationProps = { speed: 1 };
// @ts-expect-error Batched geometry must be a supported shape.
const invalidBatch: InstancesProps = { shape: "unknown", positions: [] };
// @ts-expect-error A benchmark needs a run identifier.
const missingRun: Benchmark = { frames: 30 };
// @ts-expect-error Unsupported frame scheduling mode.
const invalidMode: Canvas3DProps = { renderMode: "manual" };
// @ts-expect-error Rebuilding uses a counter to distinguish repeated requests.
const badRecovery: Canvas3DProps = { recover: true };

const clip: ClippingPlane = {normal:[0,1,0],offset:1};
const effects: CameraEffects = {toneMapping:"aces",bloom:0.3,antiAlias:"fxaa",ssao:true};
const budget: SceneBudgetProps = {instances:100,models:4};
const overlay: Html3DProps = {position:eye, offset:[0,8], occlude:true};
const angle: AngleMeasureProps = {start:eye, vertex:[0,0,0], end:[1,2,3]};
const distance: DistanceMeasureProps = {start:eye, end:[1,2,3], unit:"mm"};
const edit: TransformControlsProps = {value:{position:eye,rotation:[0,0,0],scale:[1,1,1]},
  mode:"translate", onChange(next) { adjustTransform(next,"rotate",1,0.1); }};
const document: SceneDocument = {camera:eye, objects:[{...edit.value,id:"part",kind:"model",src:"pump.glb"}]};
const history = createSceneHistory(importScene(exportScene(document)));
const pixel = camera.project(eye);
if (pixel) camera.unproject(pixel);
export const studio = {clip,effects,budget,overlay,angle,distance,edit,history};
// @ts-expect-error An unsupported tone mapper must fail type checking.
const invalidTone: CameraEffects = {toneMapping:"custom"};
// @ts-expect-error A model requires a relative source path.
const invalidObject: SceneDocument = {camera:eye,objects:[{...edit.value,id:"bad",kind:"model"}]};

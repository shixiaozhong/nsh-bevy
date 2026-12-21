// Compiled with the root tsconfig after nsh check has generated the host types.
import {
  type AnimationProps, type AxesProps, type BoxProps, type Camera3DProps,
  type Canvas3DProps, type DirectionalLightProps, type GLTFModelProps, type GridProps,
  type GroundProps, type GroupProps, type InstancesProps, type ModelInfo,
  type PointLightProps, type SphereProps, type SpotLightProps, type Vec3,
  type AmbientLightProps, type CameraController, type PointerEvent3D,
  createCameraController,
} from "../src/index";

const eye = [4, 5, 6] as const satisfies Vec3;
const camera: CameraController = createCameraController();
const props: Canvas3DProps = {
  camera,
  onRendered(frame) {
    const counters: number[] = [frame.count, frame.instanceCount, frame.batchCount];
    if (counters[0] > 0) camera.fit();
  },
};
const animation = { clip: "Disassemble", playing: true, loop: false } satisfies AnimationProps;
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

export const examples = { props, model, instances, componentProps };
// @ts-expect-error Require x, y and z.
const invalidTriplet: Vec3 = [1, 2];
// @ts-expect-error A clip selector is required when playback is configured.
const missingClip: AnimationProps = { speed: 1 };
// @ts-expect-error Batched geometry must be a supported shape.
const invalidBatch: InstancesProps = { shape: "unknown", positions: [] };

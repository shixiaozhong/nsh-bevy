import { mount, signal, Text, View } from "nsh";
import {
  Camera3D, Canvas3D, createCameraController, GLTFModel, Instances, SceneBudget,
  useGLTF, useTexture, type InstanceUpdate, type MeshData, type Vec3,
} from "nsh-bevy";
import { Action } from "../src/ui";
import { pump, weave } from "../src/assets";

const tile: MeshData = {
  positions: [[-0.72, -0.6, 0], [0.72, -0.6, 0], [0.54, 0.6, 0], [-0.54, 0.6, 0]],
  indices: [0, 1, 2, 0, 2, 3],
  uvs: [[0, 1], [1, 1], [1, 0], [0, 0]],
};
const centers: Vec3[] = [[-2, 0, 0], [0, 0, 0], [2, 0, 0]];
const angles: Vec3[] = [[0, 0, -0.3], [0, 0, 0], [0, 0, 0.3]];
const sizes = [0.85, [1, 1.25, 1], 0.85] as const;
const colors = ["#36CDBE", "#5DA9FF", "#36CDBE"];
const edit: InstanceUpdate[] = [{ index: 1, position: [0, 1.45, 0], rotation: [0, 0, 0.65], scale: 0.9, color: "#FF853E" }];

function Tiles(props: { moved: boolean; show: boolean }) {
  const model = useGLTF(pump);
  const texture = useTexture(weave);
  return <>
    <Instances id="tiles" geometry={tile} positions={centers} rotations={angles} scales={sizes} colors={colors}
      updates={props.moved ? edit : undefined} material={{ unlit: true, map: props.show ? texture.src : undefined }} />
    <If when={props.show}><GLTFModel src={model.src} scale={0.38} position={[0, -1.5, 0]} /></If>
    <Text class="text-foreground">{model.error() || texture.error() ||
      (model.state() === "ready" && texture.state() === "ready" ? "模型和纹理已就绪" : "正在预加载")}</Text>
  </>;
}

function Resources() {
  const camera = createCameraController();
  const count = signal(0);
  const moved = signal(false), show = signal(false), result = signal(""), stats = signal("");
  async function check() {
    const cast = (y: number) => camera.raycast({ origin: [0, y, 6], direction: [0, 0, -1] });
    const [base, raised] = await Promise.all([cast(0), cast(1.45)]);
    const hit = moved() ? raised : base;
    result.set(hit?.id === "tiles" && hit.instanceIndex === 1 && hit.uv && !(moved() ? base : raised)
      ? (moved() ? "上方命中实例 1" : "中心命中实例 1") : "查询异常");
  }
  return <View class="flex-1 bg-background p-4 gap-2">
    <Canvas3D camera={camera} onFault={e => result.set(e)} onRendered={f => count.set(f.count)} onStats={s => {
      if (s.idle) stats.set("模型资源 " + s.models + " · 实例 " + s.instances + " · 传输坐标 " + s.positionsSent);
    }}>
      <Camera3D position={[0, 0, 6]} projection="orthographic" height={5} />
      <SceneBudget textures={1} vertices={4} />
      <Tiles moved={moved()} show={show()} />
    </Canvas3D>
    <Text class="text-muted-foreground">{"对象 " + count() + " · " + stats()}</Text>
    <Text class="text-foreground">{result()}</Text>
    <View class="flex-row gap-2">
      <Action label={moved() ? "还原实例" : "移动实例"} onPress={() => moved.update(v => !v)} />
      <Action label="查询位置" onPress={() => { check().catch(e => result.set(String(e))); }} />
      <Action label={show() ? "隐藏资源" : "应用资源"} onPress={() => show.update(v => !v)} />
    </View>
  </View>;
}
mount(Resources);

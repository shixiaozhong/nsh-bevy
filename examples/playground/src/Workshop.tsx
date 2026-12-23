import { signal, Scroll, Text, View } from "nsh";
import { Camera3D, Canvas3D, DirectionalLight, EnvironmentMap, Line, Mesh, OrbitControls,
  type StandardMaterialProps, type Vec2, type Vec3 } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { softbox, weave, weaveGlow, weaveNormal, weaveOrm } from "./assets";

const tau = 2 * Math.PI;
function unit([x, y, z]: Vec3): Vec3 {
  const d = Math.hypot(x, y, z);
  return [x / d, y / d, z / d];
}
function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]];
}

// Sweep a circle along a torus knot. Duplicate UV seam vertices for repeat sampling.
function surface(knot: boolean) {
  const positions: Vec3[] = [], normals: Vec3[] = [], uvs: Vec2[] = [], indices: number[] = [];
  const steps = knot ? 192 : 96, sides = 24;
  function path(t: number): Vec3 {
    const r = knot ? 1.52 + 0.68 * Math.cos(3*t) : 1.61;
    const a = (knot ? 2 : 1)*t + Math.PI / 2;
    return [r*Math.cos(a), r*Math.sin(a), knot ? 0.68*Math.sin(3*t) : 0];
  }
  for (let i = 0; i <= steps; i++) {
    const t = tau*i/steps;
    const p = path(t), q = path(t+0.001), r = path(t-0.001);
    const forward = unit([q[0]-r[0], q[1]-r[1], q[2]-r[2]]);
    const x = unit(cross(forward, [0, 0, 1])), y = cross(forward, x);
    for (let j = 0; j <= sides; j++) {
      const a = tau*j/sides;
      const n = (k: number) => Math.cos(a)*x[k] + Math.sin(a)*y[k];
      const normal: Vec3 = [n(0), n(1), n(2)];
      const radius = knot ? 0.4 : 0.66;
      positions.push([p[0]+radius*n(0), p[1]+radius*n(1), p[2]+radius*n(2)]);
      normals.push(normal);
      uvs.push([i/steps, j/sides]);
      if (i < steps && j < sides) {
        const k = i*(sides+1)+j, next = k+sides+1;
        indices.push(k, k+1, next, next, k+1, next+1);
      }
    }
  }
  return { positions, normals, uvs, indices };
}

const finishes: StandardMaterialProps[] = [
  { color: "#F2F4FF", map: weave, normalMap: weaveNormal,
    metallicRoughnessMap: weaveOrm, metalness: 0.48, roughness: 0.82, clearcoat: 0.26,
    clearcoatRoughness: 0.18 },
  { color: "#EE782D", metalness: 0.94, roughness: 0.21, clearcoat: 0.5, clearcoatRoughness: 0.16 },
  { color: "#235BC0", roughness: 0.22, clearcoat: 1, clearcoatRoughness: 0.13, reflectance: 0.65 },
];

export function Workshop(props: { close: () => void }) {
  const shape = signal(0), finish = signal(0), sky = signal(1), glow = signal(false);
  const mesh = signal(surface(true));
  const line = signal(true), reset = signal(0), hit = signal("");
  const status = signal("正在加载表面…"), fault = signal("");
  const path: Vec3[] = Array.from({ length: 128 }, (_, i) => {
    const a = tau*i/128, x = 3.04*Math.cos(a), y = 1.06*Math.sin(a);
    return [x*0.94-y*0.34, x*0.34+y*0.94, 2.65*Math.sin(a)];
  });
  return (
    <View class="flex-1 flex-row bg-background">
      <View class="flex-1">
        <Canvas3D testID="workshop" reset={reset()} onFault={e => fault.set(e)}
          onPointerMissed={() => hit.set("")}
          onRendered={f => {
            fault.set("");
            status.set(f.backend + " · " + mesh().positions.length + " 顶点 · " + f.count + " 对象");
          }}>
          <Camera3D position={[0.4, 0.85, 8.3]} />
          <DirectionalLight position={[-3, 6, 4]} illuminance={2400} />
          <OrbitControls minDistance={3} maxDistance={20} />
          <If when={sky() !== 0}>
            <EnvironmentMap src={softbox} intensity={680} brightness={sky() === 2 ? 3200 : 0} />
          </If>
          <Mesh id="sculpture" positions={mesh().positions} indices={mesh().indices}
            normals={mesh().normals} uvs={mesh().uvs} rotation={[0.25, -0.23, -0.14]}
            material={{ ...finishes[finish()], emissiveMap: glow() ? weaveGlow : undefined,
              emissiveIntensity: 2, repeat: [shape() ? 5 : 10, 1] }} onClick={() => hit.set("已选曲面")} />
          <If when={line()}>
            <Line id="path" points={path} closed width={0.026}
              color={hit() === "已选轨迹" ? "#FFAC47" : "#6CCBFF"} onClick={() => hit.set("已选轨迹")} />
          </If>
        </Canvas3D>
        <View class="flex-row p-4 gap-3">
          <Text class={fault() ? "flex-1 text-sm text-destructive" : "flex-1 text-sm text-muted-foreground"}>{fault() || status()}</Text>
          <Text class="text-sm text-foreground">{hit() || "点击曲面或轨迹"}</Text>
        </View>
      </View>
      <View class="w-72 p-5 gap-4 bg-card border-l border-border">
        <Text class="text-xl font-semibold text-card-foreground">材质工坊</Text>
        <Scroll class="flex-1">
          <View class="gap-4">
            <Choices title="自定义网格" options={["三叶结", "圆环"]} value={shape()} change={i => {
              shape.set(i); mesh.set(surface(i === 0)); hit.set("");
            }} />
            <Choices title="表面材质" options={["编织", "铜金属", "蓝釉"]} value={finish()} change={i => finish.set(i)} />
            <Choices title="环境光照" options={["关闭", "摄影棚", "全景"]} value={sky()} change={i => sky.set(i)} />
            <Action label={glow() ? "关闭发光" : "开启发光"} onPress={() => glow.update(v => !v)} />
            <Action label={line() ? "隐藏轨迹" : "显示轨迹"} onPress={() => { line.update(v => !v); hit.set(""); }} />
            <Action label="复位视角" onPress={() => reset.update(n => n + 1)} />
          </View>
        </Scroll>
        <Action label="返回场景" onPress={props.close} />
      </View>
    </View>
  );
}

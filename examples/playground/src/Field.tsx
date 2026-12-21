import { signal, Text, View } from "nsh";
import { Camera3D, Canvas3D, DirectionalLight, Instances, OrbitControls, type Vec3 } from "nsh-bevy";
import { Action, Choices } from "./ui";

// A fixed, centered sample makes picking reproducible across densities.
function field(side: number): Vec3[] {
  const step = 6 / side;
  return Array.from({ length: side * side }, (_, i) => {
    const x = (i % side - Math.floor(side / 2)) * step;
    const z = (Math.floor(i / side) - Math.floor(side / 2)) * step;
    const r = Math.hypot(x, z);
    return [x, (Math.cos(4.6 * r) - 1) * 0.42 - r * 0.14, z] as Vec3;
  });
}

const sizes = [16, 50, 100];
const palettes = ["#2899FF", "#2AC69A", "#FF7330"];

export function Field(props: { close: () => void }) {
  const level = signal(0);
  const positions = signal(field(sizes[0]));
  const palette = signal(0);
  const spinning = signal(false);
  const selected = signal(-1);
  const status = signal("正在准备实例…");
  const width = () => 5.2 / sizes[level()];
  return (
    <View class="flex-1 flex-row bg-background">
      <Canvas3D testID="field" speed={spinning() ? 0.38 : 0}
        onPointerMissed={() => selected.set(-1)}
        onFault={e => status.set(e)}
        onRendered={f => status.set(f.backend + " · " + f.batchCount + " 批 · " + f.instanceCount + " 个实例")}>
        <Camera3D position={[4.5, 5.6, 7.2]} />
        <OrbitControls minDistance={2} maxDistance={25} />
        <DirectionalLight position={[-3, 6, 2]} illuminance={4900} />
        <Instances id="wave" positions={positions()} size={[width(), width(), width()]}
          color={palettes[palette()]} onClick={event => selected.set(event.instanceIndex ?? -1)} />
      </Canvas3D>
      <View class="w-72 bg-card border-l border-border p-5 gap-4">
        <Text class="text-xl font-semibold text-card-foreground">批量场景</Text>
        <Text class="text-sm text-muted-foreground">{status()}</Text>
        <Choices title="实例数量" options={["256", "2500", "10000"]} value={level()} change={i => {
          selected.set(-1);
          level.set(i);
          positions.set(field(sizes[i]));
        }} />
        <Choices title="共享材质" options={["海蓝", "松绿", "橘红"]} value={palette()} change={i => palette.set(i)} />
        <Text class="text-sm text-foreground">{selected() < 0 ? "点击方块查看索引" : "实例索引 " + selected()}</Text>
        <Action label="选择中心实例" onPress={() => selected.set(Math.floor(sizes[level()] / 2) * (sizes[level()] + 1))} />
        <Action primary label={spinning() ? "停止旋转" : "旋转阵列"} onPress={() => spinning.update(v => !v)} />
        <View class="flex-1" />
        <Action label="返回场景" onPress={props.close} />
      </View>
    </View>
  );
}

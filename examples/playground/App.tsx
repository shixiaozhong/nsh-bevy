import { batch, mount, reduceMotion, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Camera3D, Canvas3D, DirectionalLight, type FrameInfo } from "nsh-bevy";
import { Cube, Orbit, palettes, Peaks } from "./src/models";
import { Action, Choices } from "./src/ui";

const models = ["魔方", "星轨", "峰阵"];
const rates = [0.28, 0.62, 1.35];

function App() {
  const model = signal(0);
  const palette = signal(0);
  const rate = signal(1);
  const playing = signal(!reduceMotion());
  const reset = signal(0);
  const status = signal("正在连接 Bevy…");
  const fault = signal("");

  function rendered(info: FrameInfo) {
    fault.set("");
    status.set(`${info.backend}    /    ${info.width} × ${info.height}    /    ${info.count} 个实体`);
  }

  function defaults() {
    batch(() => {
      model.set(0);
      palette.set(0);
      rate.set(1);
      playing.set(!reduceMotion());
      reset.update((n) => n + 1);
    });
  }

  return (
    <View class="flex-1 flex-row bg-background">
      <View class="flex-1">
        <Canvas3D
          speed={playing() ? rates[rate()] : 0}
          reset={reset()}
          onRendered={rendered}
          onFault={(error) => fault.set(error)}
        >
          <Camera3D position={[4.7, 3.7, 7]} />
          <DirectionalLight position={[1.8, 6, 4]} illuminance={3100} />
          <If when={model() === 0}><Cube colors={palettes[palette()]} /></If>
          <If when={model() === 1}><Orbit colors={palettes[palette()]} /></If>
          <If when={model() === 2}><Peaks colors={palettes[palette()]} /></If>
        </Canvas3D>
        <View class="flex-row items-center px-5 h-11 gap-3 border-t border-border">
          <Text class="text-sm font-semibold text-foreground">{models[model()]}</Text>
          <Text class={fault() ? "text-sm text-destructive flex-1" : "text-sm text-muted-foreground flex-1"}>
            {fault() || status()}
          </Text>
        </View>
      </View>
      <View class="w-72 border-l border-border bg-card p-6 gap-6">
        <View class="gap-1">
          <Text class="text-xl font-semibold text-card-foreground">场景控制</Text>
          <Text class="text-sm text-muted-foreground">NSH 0.10.1  ×  Bevy 0.20.1</Text>
        </View>
        <Choices title="模型" options={models} value={model()} change={(i) => model.set(i)} />
        <Choices title="配色" options={["冰川", "日落", "青竹"]} value={palette()} change={(i) => palette.set(i)} />
        <Choices title="转速" options={["慢速", "标准", "快速"]} value={rate()} change={(i) => rate.set(i)} />
        <View class="flex-1" />
        <View class="gap-2">
          <Action primary label={playing() ? "暂停旋转" : "开始旋转"} onPress={() => playing.update((v) => !v)} />
          <Action label="重置场景" onPress={defaults} />
        </View>
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main" title="NSH × Bevy   /   场景实验室"
    defaultSize={{ width: 1000, height: 634 }} minSize={{ width: 760, height: 540 }}>
    {App}
  </Window>
));

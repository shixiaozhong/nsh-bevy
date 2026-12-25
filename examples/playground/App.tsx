import { batch, mount, reduceMotion, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Camera3D, Canvas3D, DirectionalLight, GLTFModel, Group, OrbitControls, Sphere, type FrameInfo } from "nsh-bevy";
import { Cube, Equipment, Orbit, palettes, Peaks } from "./src/models";
import { Compare } from "./src/Compare";
import { Field } from "./src/Field";
import { Workshop } from "./src/Workshop";
import { Studio } from "./src/Studio";
import { Lab } from "./src/Lab";
import { Lighting } from "./src/Lighting";
import { Viewer } from "./src/Viewer";
import { Action, Choices } from "./src/ui";
import { aster } from "./src/assets";

const models = ["Cube", "Orbit", "Peaks", "Spaceship", "Equipment"];
const rates = [0.28, 0.62, 1.35];

function App() {
  const page = signal("scene");
  const home = () => page.set("scene");
  return (
    <View class="flex-1">
      <If when={page() === "scene"}><Playground open={(name) => page.set(name)} /></If>
      <If when={page() === "compare"}><Compare close={home} /></If>
      <If when={page() === "viewer"}><Viewer close={home} /></If>
      <If when={page() === "workshop"}><Workshop close={home} /></If>
      <If when={page() === "studio"}><Studio close={home} /></If>
      <If when={page() === "lab"}><Lab close={home} /></If>
      <If when={page() === "field"}><Field close={home} /></If>
      <If when={page() === "lighting"}><Lighting close={home} /></If>
    </View>
  );
}

function Playground(props: { open: (name: string) => void }) {
  const selected = signal("");
  const finish = signal(0);
  const model = signal(0);
  const palette = signal(0);
  const rate = signal(1);
  const pose = signal(0);
  const playing = signal(!reduceMotion());
  const reset = signal(0);
  const status = signal("Connecting to Bevy...");
  const fault = signal("");

  function rendered(info: FrameInfo) {
    fault.set("");
    status.set(`${info.backend}    /    ${info.width} × ${info.height}    /    ${info.count} entities`);
  }

  function defaults() {
    batch(() => {
      selected.set("");
      finish.set(0);
      model.set(0);
      palette.set(0);
      rate.set(1);
      pose.set(0);
      playing.set(!reduceMotion());
      reset.update((n) => n + 1);
    });
  }

  return (
    <View class="flex-1 flex-row bg-background">
      <View class="flex-1">
        <Canvas3D testID="canvas"
          onPointerMissed={() => selected.set("")}
          speed={playing() ? rates[rate()] : 0}
          reset={reset()}
          onRendered={rendered}
          onFault={(error) => fault.set(error)}
        >
          <OrbitControls minDistance={4} maxDistance={22} />
          <Camera3D position={[4.7, 3.7, 7]} />
          <DirectionalLight position={[1.8, 6, 4]} illuminance={3100} />
          <Group
            rotation={pose() === 1 ? [0.18, 0.34, -0.42] : [0, 0, 0]}
            scale={pose() === 2 ? 0.68 : 1}>
            <If when={model() === 0}><Cube colors={palettes[palette()]} /></If>
            <If when={model() === 1}><Orbit colors={palettes[palette()]} /></If>
            <If when={model() === 2}><Peaks colors={palettes[palette()]} /></If>
            <If when={model() === 3}>
              <Group rotation={[0, 0.38, 0]} position={[0, 0.18, 0]}>
                <GLTFModel src={aster} scale={1.22} />
                <Sphere position={[0, -1.92, 0]} scale={[1, 1.6, 1]} radius={0.16} color={palettes[palette()][2]} />
                <Sphere position={[0, -2.35, 0]} radius={0.10} color={palettes[palette()][3]} />
              </Group>
            </If>
            <If when={model() === 4}>
              <Equipment colors={palettes[palette()]} finish={finish()} selected={selected()}
                select={(name) => selected.set(selected() === name ? "" : name)} />
            </If>
          </Group>
        </Canvas3D>
        <View class="flex-row items-center px-5 h-11 gap-3 border-t border-border">
          <Text class="text-sm font-semibold text-foreground">{models[model()]}</Text>
          <Text class={fault() ? "text-sm text-destructive flex-1" : "text-sm text-muted-foreground flex-1"}>
            {fault() || status()}
          </Text>
          <If when={model() === 4}>
            <Text class="text-sm font-medium text-foreground">{selected() ? "Selected " + selected() : "Click equipment to inspect selection"}</Text>
          </If>
        </View>
      </View>
      <View class="w-80 border-l border-border bg-card p-5 gap-4">
        <View class="flex-row items-center gap-3">
          <Text class="flex-1 text-xl font-semibold text-card-foreground">Scene Controls</Text>
          <View class="w-36"><Action label="3D Device Viewer" onPress={() => props.open("viewer")} /></View>
        </View>
        <Choices title="Model" options={models} value={model()} change={(i) => batch(() => {
          selected.set("");
          if (i === 4) { playing.set(false); pose.set(0); }
          model.set(i);
          reset.update((n) => n + 1);
        })} />
        <Choices title="Palette" options={["Glacier", "Sunset", "Bamboo"]} value={palette()} change={(i) => palette.set(i)} />
        <Choices title="Pose" options={["Default", "Tilted", "Scaled"]} value={pose()} change={(i) => pose.set(i)} />
        <If when={model() === 4}>
          <Choices title="Shell Material" options={["Matte", "Metal", "Translucent"]} value={finish()} change={(i) => finish.set(i)} />
        </If>
        <If when={model() !== 4}>
          <Choices title="Speed" options={["Slow", "Normal", "Fast"]} value={rate()} change={(i) => rate.set(i)} />
        </If>
        <View class="flex-1" />
        <Action label="App Studio" onPress={() => props.open("studio")} />
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="Material Workshop" onPress={() => props.open("workshop")} /></View>
          <View class="flex-1"><Action label="Batched Field" onPress={() => props.open("field")} /></View>
          <View class="flex-1"><Action label="Lighting & Animation" onPress={() => props.open("lighting")} /></View>
        </View>
        <View class="gap-2">
          <View class="flex-row gap-2">
            <View class="flex-1"><Action primary label={playing() ? "Pause Rotation" : "Start Rotation"} onPress={() => playing.update((v) => !v)} /></View>
            <View class="flex-1"><Action label="Dual Canvas" onPress={() => props.open("compare")} /></View>
          </View>
          <View class="flex-row gap-2">
            <View class="flex-1"><Action label="Reset Scene" onPress={defaults} /></View>
            <View class="flex-1"><Action label="Performance Lab" onPress={() => props.open("lab")} /></View>
          </View>
        </View>
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main" title="NSH × Bevy   /   Scene Playground"
    defaultSize={{ width: 1040, height: 680 }} minSize={{ width: 820, height: 604 }}>
    {App}
  </Window>
));

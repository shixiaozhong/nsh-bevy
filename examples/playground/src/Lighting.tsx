import { signal, Text, View } from "nsh";
import { AmbientLight, Axes, Camera3D, Canvas3D, DirectionalLight, GLTFModel,
  Grid, Ground, OrbitControls, PointLight, SpotLight } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { pump } from "./assets";

export function Lighting(props: { close: () => void }) {
  const lighting = signal(0);
  const shadows = signal(true);
  const guides = signal(true);
  const playing = signal(false);
  const speed = signal(1);
  const restart = signal(0), time = signal(0);
  function seek(seconds: number) {
    playing.set(false);
    time.set(seconds);
    restart.update(i => i + 1);
  }
  const clip = signal("Loading clip...");
  const fault = signal("");
  return (
    <View class="flex-1 flex-row bg-background">
      <Canvas3D testID="studio" onFault={message => fault.set(message)} onRendered={() => fault.set("")}>
        <Camera3D position={[-5.4, 4, 9.2]} />
        <OrbitControls minDistance={3} maxDistance={26} />
        <AmbientLight brightness={180} />
        <DirectionalLight position={[-4, 6, 3]} illuminance={lighting() === 0 ? 4700 : 1700}
          shadows={shadows() && lighting() === 0} />
        <If when={lighting() === 1}>
          <PointLight position={[-1, 3.6, 1.5]} color="#FFB15A" intensity={1150000} shadows={shadows()} />
        </If>
        <If when={lighting() === 2}>
          <SpotLight position={[2, 4.5, 2]} target={[0, 0, 0]} color="#6DD8FF"
            angle={0.54} intensity={1800000} shadows={shadows()} />
        </If>
        <Ground y={-1.29} size={11} color="#354560" />
        <If when={guides()}>
          <Grid y={-1.278} size={11} divisions={22} color="#475974" />
          <Axes position={[-3.2, -1.26, 1.8]} size={1.35} />
        </If>
        <GLTFModel src={pump} onLoad={info => clip.set(info.animations[0] ?? "Missing clip")}
          animation={{ clip: "Disassemble", playing: playing(), loop: true,
            speed: [0.5, 1, 2][speed()], restart: restart(), time: time() }} />
      </Canvas3D>
      <View class="w-72 bg-card border-l border-border p-5 gap-4">
        <Text class="text-xl font-semibold text-card-foreground">Lighting & Animation</Text>
        <Text class={fault() ? "text-sm text-destructive" : "text-sm text-muted-foreground"}>{fault() || clip()}</Text>
        <Choices title="Key Light" options={["Directional", "Point", "Spot"]} value={lighting()} change={i => lighting.set(i)} />
        <Choices title="Playback Speed" options={["0.5x", "1x", "2x"]} value={speed()} change={i => speed.set(i)} />
        <Action primary label={playing() ? "Pause Animation" : "Play Animation"} onPress={() => playing.update(v => !v)} />
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="First Frame" onPress={() => seek(0)} /></View>
          <View class="flex-1"><Action label="Seek 1s" onPress={() => seek(1)} /></View>
        </View>
        <Action label={shadows() ? "Disable Shadows" : "Enable Shadows"} onPress={() => shadows.update(v => !v)} />
        <Action label={guides() ? "Hide Guides" : "Show Guides"} onPress={() => guides.update(v => !v)} />
        <View class="flex-1" />
        <Action label="Back to Scene" onPress={props.close} />
      </View>
    </View>
  );
}

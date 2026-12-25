import { signal, Text, View } from "nsh";
import { Camera3D, Canvas3D, createCameraController, DirectionalLight,
  GLTFModel, ModelNode, OrbitControls, type RendererState } from "nsh-bevy";
import { Action } from "./ui";
import { labels } from "./Viewer";
import { pump } from "./assets";

function Pane(props: { side: "Left" | "Right" }) {
  const left = props.side === "Left";
  const camera = createCameraController();
  const recover = signal(0);
  const selected = signal(left ? "" : "Motor");
  const size = signal("");
  const status = signal("Loading pump...");
  const fault = signal("");
  function lifecycle(info: RendererState) {
    if (info.state === "ready") {
      status.set(props.side + " ready · " + info.generation);
    } else if (info.state === "recovering") {
      status.set("Rebuilding canvas...");
    } else {
      fault.set(info.state === "deviceLost" ? "Device lost; restart the app" : "Rendering failed; rebuild canvas");
    }
  }
  return (
    <View class="flex-1 bg-card">
      <View class="flex-row items-center p-4 gap-2">
        <Text class="flex-1 text-base font-semibold text-card-foreground">{left ? "Assembly View" : "Service View"}</Text>
        <Text class="text-sm text-muted-foreground">{size()}</Text>
      </View>
      <Canvas3D testID={left ? "assembly" : "inspection"} camera={camera}
        recover={recover()} onRendererState={lifecycle}
        onFault={message => { if (!fault()) fault.set(message); }}
        onRendered={f => { fault.set(""); size.set(f.backend + "  ·  " + f.width + " × " + f.height); }}
        onPointerMissed={() => selected.set("")}>
        <Camera3D position={left ? [-4.3, 3.4, 7.6] : [3.8, 3.1, 7.5]} />
        <OrbitControls minDistance={0.5} maxDistance={30} />
        <DirectionalLight position={[-3, 6, 5]} illuminance={4100} />
        <GLTFModel id="pump" src={pump} onClick={e => selected.set(e.nodeName ?? "")}>
          <ModelNode name="Motor" position={left ? undefined : [0, 0.7, 0]}
            highlighted={selected() === "Motor"} />
          <ModelNode name="Pump" highlighted={selected() === "Pump"} />
        </GLTFModel>
      </Canvas3D>
      <View class="p-4 gap-3">
        <View class="flex-row items-center gap-2">
          <Text class={fault() ? "flex-1 text-sm text-destructive" : "flex-1 text-sm text-muted-foreground"}>{fault() || status()}</Text>
          <Text class="text-sm font-medium text-card-foreground">{labels[selected()] ?? (selected() || "Click to select part")}</Text>
        </View>
        <View class="flex-row gap-2">
          <View class="flex-1"><Action primary label={"Focus " + props.side + " Motor"}
            onPress={() => { selected.set("Motor"); camera.focus("pump", "Motor"); }} /></View>
          <View class="flex-1"><Action label={"Reset " + props.side}
            onPress={() => { selected.set(left ? "" : "Motor"); camera.reset(); }} /></View>
          <View class="flex-1"><Action label={"Rebuild " + props.side}
            onPress={() => { fault.set(""); recover.update(n => n + 1); }} /></View>
        </View>
      </View>
    </View>
  );
}

export function Compare(props: { close: () => void }) {
  const single = signal(false);
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center p-4 gap-3 border-b border-border">
        <Text class="flex-1 text-xl font-semibold text-foreground">Dual Canvas Compare</Text>
        <View class="w-32"><Action label={single() ? "Show Right" : "Hide Right"} onPress={() => single.update(v => !v)} /></View>
        <View class="w-28"><Action label="Back to Scene" onPress={props.close} /></View>
      </View>
      <View class="flex-1 flex-row gap-1 bg-border">
        <Pane side="Left" />
        <If when={!single()}><Pane side="Right" /></If>
      </View>
    </View>
  );
}

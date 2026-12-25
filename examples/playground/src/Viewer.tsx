import { Scroll, signal, Text, View } from "nsh";
import {
  Camera3D, Canvas3D, createCameraController, DirectionalLight, GLTFModel,
  ModelNode, OrbitControls, type ModelNodeInfo,
} from "nsh-bevy";
import { Action, NodeRow } from "./ui";
import { pump } from "./assets";

export const labels: Record<string, string> = {
  PumpSet: "Pump Assembly", Base: "Base Frame", Pump: "Pump Casing", Inlet: "Inlet Flange",
  Outlet: "Outlet Flange", Coupling: "Coupling", Motor: "Drive Motor", Fan: "Fan Shroud", Terminal: "Terminal Box",
};
const alertPaint = { color: "#FC3432", emissive: "#A10906", roughness: 0.48 };

export function Viewer(props: { close: () => void }) {
  const camera = createCameraController();
  const nodes = signal<ModelNodeInfo[]>([]);
  const selected = signal("");
  const hover = signal("");
  const hidden = signal<string[]>([]);
  const alarm = signal("");
  const lifted = signal("");
  const fault = signal("");
  const status = signal("Loading model...");
  const find = (name: string) => nodes().find(n => n.name === name);
  const label = (name: string) => labels[name] ?? name;
  function invisible(name: string): boolean {
    const parent = find(name)?.parent;
    return hidden().includes(name) || (!!parent && invisible(parent));
  }
  function toggle() {
    const name = selected();
    hidden.update(list => list.includes(name) ? list.filter(n => n !== name) : [...list, name]);
    hover.set("");
  }
  function reset() {
    selected.set("");
    hover.set("");
    hidden.set([]);
    lifted.set("");
    alarm.set("");
    camera.reset();
  }

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center px-4 gap-4 h-16 border-b border-border">
        <View class="w-24"><Action label="Back to Scene" onPress={props.close} /></View>
        <Text class="flex-1 text-lg font-semibold text-foreground">3D Device Viewer</Text>
        <Text class="text-sm text-muted-foreground">P-01   /   Pump Assembly</Text>
        <View class="w-24"><Action label="Reset All" onPress={reset} /></View>
      </View>
      <View class="flex-1 flex-row">
        <View class="w-48 p-3 gap-3 border-r border-border bg-card">
          <Text class="text-sm font-semibold text-card-foreground px-2">Model Tree</Text>
          <Scroll class="flex-1">
            <Each of={nodes()}>{(node) => (
              <NodeRow label={label(node().name)} selected={selected() === node().name}
                indent={!node().parent ? 0 : node().parent === "PumpSet" ? 1 : 2}
                state={invisible(node().name) ? "Hidden" : alarm() === node().name ? "Alert" : selected() === node().name ? "Selected" : ""}
                onPress={() => selected.set(node().name)} />
            )}</Each>
          </Scroll>
          <Text class="text-sm text-muted-foreground px-2">{nodes().length + " nodes"}</Text>
        </View>
        <View class="flex-1">
          <Canvas3D testID="pump" camera={camera}
            onFault={(msg) => fault.set(msg)}
            onRendered={(frame) => { fault.set(""); status.set(frame.backend + "   /   " + frame.width + " × " + frame.height); }}
            onPointerMissed={() => selected.set("")}>
            <Camera3D position={[-4.3, 3.4, 7.6]} />
            <DirectionalLight position={[-3, 6, 5]} illuminance={3900} />
            <OrbitControls minDistance={0.25} maxDistance={35} />
            <GLTFModel id="pump" src={pump}
              onLoad={(info) => { nodes.set(info.nodes); camera.fit(); }}
              onError={(message) => fault.set(message)}
              onClick={(e) => selected.set(e.nodeName ?? "")}
              onPointerMove={(e) => hover.set(e.nodeName ?? "")}
              onPointerLeave={() => hover.set("")}>
              <Each of={nodes()}>{(node) => (
                <ModelNode name={node().name} visible={!hidden().includes(node().name)}
                  position={lifted() === node().name ? [0, 0.85, 0] : undefined}
                  material={alarm() === node().name ? alertPaint : undefined}
                  highlighted={alarm() === node().name ? false :
                    selected() === node().name || hover() === node().name ? true : undefined} />
              )}</Each>
            </GLTFModel>
          </Canvas3D>
          <View class="flex-row items-center gap-2 p-3">
            <Text class={fault() ? "flex-1 text-sm text-destructive" : "flex-1 text-sm text-muted-foreground"}>
              {fault() || status()}
            </Text>
            <View class="w-24"><Action label="Fit All" onPress={() => camera.fit()} /></View>
            <View class="w-24"><Action label="Default View" onPress={() => camera.reset()} /></View>
          </View>
        </View>
        <View class="w-56 p-4 gap-3 border-l border-border bg-card">
          <Text class="text-sm font-semibold text-card-foreground">Part Inspector</Text>
          <If when={!selected()}>
            <Text class="text-sm text-muted-foreground">Select a part in the model or tree</Text>
          </If>
          <If when={!!selected()}>
            <View class="gap-1">
              <Text class="text-xl font-semibold text-foreground">{label(selected())}</Text>
              <Text class="text-sm text-muted-foreground">{selected()}</Text>
            </View>
            <Text class="text-sm text-foreground">{"Parent   " + label(find(selected())?.parent ?? "None")}</Text>
            <Text class="text-sm text-foreground">{"Meshes   " + (find(selected())?.meshCount ?? 0)}</Text>
            <Text class={alarm() === selected() ? "text-sm text-destructive" : "text-sm text-muted-foreground"}>
              {invisible(selected()) ? "Hidden" : alarm() === selected() ? "Alert Active" : "Visible"}
            </Text>
            <If when={!invisible(selected())}>
              <Action primary label="Focus Part" onPress={() => camera.focus("pump", selected())} />
              <Action label={lifted() === selected() ? "Lower Part" : "Lift Part"}
                onPress={() => lifted.update(v => v === selected() ? "" : selected())} />
              <Action label={alarm() === selected() ? "Clear Alert" : "Simulate Alert"}
                onPress={() => alarm.update(v => v === selected() ? "" : selected())} />
            </If>
            <If when={!invisible(selected()) || hidden().includes(selected())}>
              <Action label={hidden().includes(selected()) ? "Show Part" : "Hide Part"} onPress={toggle} />
            </If>
            <If when={invisible(selected()) && !hidden().includes(selected())}>
              <Text class="text-sm text-muted-foreground">Show parent node first</Text>
            </If>
          </If>
          <View class="flex-1" />
          <Text class="text-sm text-muted-foreground">Drag to orbit · Scroll to zoom</Text>
        </View>
      </View>
    </View>
  );
}

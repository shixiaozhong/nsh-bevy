import { Scroll, signal, Text, View } from "nsh";
import {
  Camera3D, Canvas3D, createCameraController, DirectionalLight, GLTFModel,
  ModelNode, OrbitControls, type ModelNodeInfo,
} from "nsh-bevy";
import { Action, NodeRow } from "./ui";
import { pump } from "./assets";

export const labels: Record<string, string> = {
  PumpSet: "离心泵组", Base: "底座", Pump: "泵壳", Inlet: "进口法兰",
  Outlet: "出口法兰", Coupling: "联轴器", Motor: "驱动电机", Fan: "风扇罩", Terminal: "接线盒",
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
  const status = signal("载入模型…");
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
        <View class="w-24"><Action label="返回场景" onPress={props.close} /></View>
        <Text class="flex-1 text-lg font-semibold text-foreground">三维设备查看器</Text>
        <Text class="text-sm text-muted-foreground">P-01   /   离心泵组</Text>
        <View class="w-24"><Action label="全部还原" onPress={reset} /></View>
      </View>
      <View class="flex-1 flex-row">
        <View class="w-48 p-3 gap-3 border-r border-border bg-card">
          <Text class="text-sm font-semibold text-card-foreground px-2">模型结构</Text>
          <Scroll class="flex-1">
            <Each of={nodes()}>{(node) => (
              <NodeRow label={label(node().name)} selected={selected() === node().name}
                indent={!node().parent ? 0 : node().parent === "PumpSet" ? 1 : 2}
                state={invisible(node().name) ? "隐藏" : alarm() === node().name ? "告警" : selected() === node().name ? "已选" : ""}
                onPress={() => selected.set(node().name)} />
            )}</Each>
          </Scroll>
          <Text class="text-sm text-muted-foreground px-2">{nodes().length + " 个节点"}</Text>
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
            <View class="w-24"><Action label="适配全部" onPress={() => camera.fit()} /></View>
            <View class="w-24"><Action label="初始视角" onPress={() => camera.reset()} /></View>
          </View>
        </View>
        <View class="w-56 p-4 gap-3 border-l border-border bg-card">
          <Text class="text-sm font-semibold text-card-foreground">零件属性</Text>
          <If when={!selected()}>
            <Text class="text-sm text-muted-foreground">在模型或左侧列表中选择零件</Text>
          </If>
          <If when={!!selected()}>
            <View class="gap-1">
              <Text class="text-xl font-semibold text-foreground">{label(selected())}</Text>
              <Text class="text-sm text-muted-foreground">{selected()}</Text>
            </View>
            <Text class="text-sm text-foreground">{"上级   " + label(find(selected())?.parent ?? "无")}</Text>
            <Text class="text-sm text-foreground">{"网格   " + (find(selected())?.meshCount ?? 0)}</Text>
            <Text class={alarm() === selected() ? "text-sm text-destructive" : "text-sm text-muted-foreground"}>
              {invisible(selected()) ? "已隐藏" : alarm() === selected() ? "模拟告警中" : "正常显示"}
            </Text>
            <If when={!invisible(selected())}>
              <Action primary label="聚焦零件" onPress={() => camera.focus("pump", selected())} />
              <Action label={lifted() === selected() ? "放回零件" : "抬起零件"}
                onPress={() => lifted.update(v => v === selected() ? "" : selected())} />
              <Action label={alarm() === selected() ? "解除告警" : "模拟告警"}
                onPress={() => alarm.update(v => v === selected() ? "" : selected())} />
            </If>
            <If when={!invisible(selected()) || hidden().includes(selected())}>
              <Action label={hidden().includes(selected()) ? "显示零件" : "隐藏零件"} onPress={toggle} />
            </If>
            <If when={invisible(selected()) && !hidden().includes(selected())}>
              <Text class="text-sm text-muted-foreground">请先显示上级节点</Text>
            </If>
          </If>
          <View class="flex-1" />
          <Text class="text-sm text-muted-foreground">拖动环绕 · 滚轮缩放</Text>
        </View>
      </View>
    </View>
  );
}

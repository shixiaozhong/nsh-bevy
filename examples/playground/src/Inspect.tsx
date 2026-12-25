import { signal, Text, View } from "nsh";
import { Camera3D, Canvas3D, DirectionalLight, GLTFModel, ModelNode, OrbitControls, type Vec3 } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { labels } from "./Viewer";
import { pump } from "./assets";

const offsets: Record<string, Vec3> = {
  Base:[0,-0.55,0], Pump:[-0.5,0,0], Inlet:[-1.1,0,0], Outlet:[-0.5,0.65,0],
  Coupling:[0,0.2,0], Motor:[0.55,0,0], Fan:[1.25,0,0], Terminal:[0.55,0.75,0],
};
const parts = Object.keys(offsets);
const normals: Vec3[] = [[1,0,0],[0,1,0],[0,0,1]];
export function Inspect() {
  const mode = signal(0), selected = signal("Motor"), axis = signal(2), depth = signal(0);
  const status = signal("Loading...");
  const xray = { color:"#88BEFE", opacity:0.15, roughness:0.5, doubleSided:true };
  return <View class="flex-1 flex-row">
    <Canvas3D onFault={e => status.set(e)} testID="inspect">
      <Camera3D position={[-3,3.1,9.4]} />
      <OrbitControls />
      <DirectionalLight position={[-3,6,5]} illuminance={4200} />
      <GLTFModel src={pump} onLoad={() => status.set("Assembly ready")} onClick={e => {
        if (e.nodeName && parts.includes(e.nodeName)) selected.set(e.nodeName);
      }}>
        <ModelNode name="PumpSet" clip={mode()===1 ? {normal:normals[axis()],offset:depth()} : undefined} />
        <Each of={parts}>{name => (
          <ModelNode name={name()} position={mode()===2 ? offsets[name()] : undefined}
            visible={mode()!==3 || name()===selected()} highlighted={name()===selected()}
            material={mode()===4 && name()!==selected() ? xray : undefined} />
        )}</Each>
      </GLTFModel>
    </Canvas3D>
    <View class="w-72 p-4 gap-3 bg-card border-l border-border">
      <Text class="text-xl font-semibold text-card-foreground">Assembly Inspect</Text>
      <Choices title="Inspect Mode" options={["Assembly","Section","Explode","Isolate","X-Ray"]} value={mode()} change={v => mode.set(v)} />
      <Text class="text-card-foreground">{"Current Part   "+labels[selected()]}</Text>
      <Action label="Next Part" onPress={() => selected.set(parts[(parts.indexOf(selected())+1)%parts.length])} />
      <If when={mode()===1}>
        <Choices title="Section Normal" options={["X","Y","Z"]} value={axis()} change={i => {axis.set(i); depth.set(0);}} />
        <Text class="text-card-foreground">{"Offset   "+depth().toFixed(2)}</Text>
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="Step Back" onPress={() => depth.update(v => Math.max(-2.5,v-0.2))} /></View>
          <View class="flex-1"><Action label="Step Forward" onPress={() => depth.update(v => Math.min(2.5,v+0.2))} /></View>
        </View>
      </If>
      <Text class="text-sm text-muted-foreground">{status()}</Text>
    </View>
  </View>;
}

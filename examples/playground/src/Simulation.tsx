import { Scroll, signal, Text, View } from "nsh";
import {
  Box, Camera3D, Canvas3D, DirectionalLight, ParticleEmitter, Physics, RigidBody, Sphere, Text3D,
  createCameraController, type SceneObjectInfo, type Vec3,
} from "nsh-bevy";
import { Action, NodeRow } from "./ui";

const floor: Vec3 = [5, 0.24, 2];
const coordinates = (value?: Vec3) => value?.map(n => n.toFixed(2)).join("   ") ?? "—";
const kinds: Record<SceneObjectInfo["kind"], string> = {
  physics: "Physics", dynamic: "Dynamic", fixed: "Fixed", particles: "Particles",
  mesh: "Mesh", model: "Model", group: "Group", instances: "Instances",
};

export function Simulation() {
  const camera = createCameraController();
  const paused = signal(true), reset = signal(0), particles = signal(false);
  const objects = signal<SceneObjectInfo[]>([]), selected = signal("Ball"), fault = signal("");
  const current = () => objects().find(o => o.id === selected());
  const ball = () => objects().find(o => o.id === "Ball");
  const state = () => {
    const body = ball();
    if (!body) return "Waiting for scene";
    if (body.sleeping) return "Ball asleep";
    if (paused()) return body.position[1] > 0.4 ? "Ball ready" : "Simulation paused";
    return "Simulation running";
  };
  return <View class="flex-1 flex-row">
    <Canvas3D testID="simulation" camera={camera} onInspect={items => objects.set(items)} onFault={e => fault.set(e)}>
      <Camera3D position={[0, 0, 7]} projection="orthographic" height={5.5} />
      <DirectionalLight position={[-3, 6, 4]} illuminance={4600} />
      <Text3D id="Title" text="NSH" position={[0, 1.72, 0]} rotation={[0.1, -0.22, 0]}
        height={0.82} depth={0.26} color="#70D5E5" onClick={() => selected.set("Title")} />
      <Physics paused={paused()}>
        <RigidBody id="Ball" position={[-1.23, 0.55, 0]} radius={0.53} restitution={0.55} reset={reset()}
          onClick={() => selected.set("Ball")}>
          <Sphere id="BallMesh" radius={0.53} color="#F5A14C" />
        </RigidBody>
        <RigidBody id="Platform" type="fixed" position={[0, -1.86, 0]} size={floor} onClick={() => selected.set("Platform")}>
          <Box id="PlatformMesh" size={floor} color="#6986A5" />
        </RigidBody>
      </Physics>
      <If when={particles()}>
        <ParticleEmitter id="Sparks" position={[1.18, -0.34, 0]} loop count={420} speed={1.1}
          size={0.055} radius={0.12} lifetime={1.15} color="#60F6CD" />
      </If>
    </Canvas3D>
    <Scroll class="w-72 border-l border-border bg-card">
      <View class="p-4 gap-3">
        <Text class="text-xl font-semibold text-card-foreground">Physics & Particles</Text>
        <Text class={fault() ? "text-sm text-destructive" : "text-sm text-muted-foreground"}>{fault() || state()}</Text>
        <View class="flex-row gap-2">
          <View class="flex-1"><Action primary label={paused() ? "Start Sim" : "Pause Sim"} onPress={() => paused.update(v => !v)} /></View>
          <View class="flex-1"><Action label="Reset Ball" onPress={() => { paused.set(true); reset.update(v => v+1); }} /></View>
        </View>
        <Action label={particles() ? "Stop Particles" : "Start Particles"} onPress={() => particles.update(v => !v)} />
        <Text class="text-base font-semibold text-card-foreground">Scene Inspector</Text>
        <View class="gap-1">
          <Each of={objects().filter(o => o.kind !== "physics" && (!o.parent || o.kind !== "mesh"))}>{item => (
            <NodeRow label={item().id} state={kinds[item().kind]} indent={0} selected={selected() === item().id}
              onPress={() => selected.set(item().id)} />
          )}</Each>
        </View>
        <Text class="text-sm text-card-foreground">{current() ? "Selected " + selected() : "Object removed"}</Text>
        <Text class="text-sm text-muted-foreground">{"Position   " + coordinates(current()?.position)}</Text>
        <Text class="text-sm text-muted-foreground">{"Velocity   " + coordinates(current()?.velocity)}</Text>
        <View class="flex-row gap-2">
          <If when={!!current() && current()?.kind !== "particles"}>
            <View class="flex-1"><Action label="Focus Object" onPress={() => camera.focus(selected())} /></View>
          </If>
          <View class="flex-1"><Action label="Reset View" onPress={() => camera.reset()} /></View>
        </View>
      </View>
    </Scroll>
  </View>;
}

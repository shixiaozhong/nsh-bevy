import { batch, reduceMotion, signal, Text, View } from "nsh";
import { Box, Camera3D, Canvas3D, createObjectRef, Group, OrbitControls, Sphere,
  useScene, useFrame } from "nsh-bevy";
import { Action } from "./ui";

function Drive(props: { report: (degrees: number) => void }) {
  const scene = useScene();
  let last = 0;
  useFrame(({ delta, elapsed }) => {
    const rotor = scene.getObject("rotor");
    if (!rotor) return;
    rotor.rotateY(2 * delta);
    if (elapsed - last >= 0.1) {
      props.report(Math.floor(rotor.getTransform().rotation[1] * 180 / Math.PI) % 360);
      last = elapsed;
    }
  });
  return null;
}

export function RuntimeLab() {
  const rotor = createObjectRef(), cover = createObjectRef(), rails = createObjectRef();
  const running = signal(false), raised = signal(false), degrees = signal(0), fault = signal("");
  function lift() {
    const up = !raised();
    const target = { position: [0, up ? 1.25 : 0, 0] as const };
    batch(() => {
      for (const ref of [cover, rails]) {
        if (reduceMotion()) ref.current?.setTransform(target);
        else ref.current?.animateTo(target, { durationMs: 650 });
      }
      raised.set(up);
    });
  }
  function reset() {
    running.set(false);
    for (const ref of [rotor, cover, rails]) ref.current?.reset();
    raised.set(false);
    degrees.set(0);
  }
  return <View class="flex-1 flex-row">
    <Canvas3D onFault={e => fault.set(e)}>
      <Camera3D position={[3.6, 3.2, 5.4]} />
      <OrbitControls />
      <Box size={[3.4, 0.22, 3.4]} position={[0, -0.64, 0]} color="#354968" />
      <Box size={[0.35, 0.54, 0.35]} position={[0, -0.27, 0]} color="#809AB7" />
      <Box size={[0.08, 1.38, 0.12]} position={[-1.52, 0.16, 0]} color="#809AB7" />
      <Box size={[0.08, 1.38, 0.12]} position={[1.52, 0.16, 0]} color="#809AB7" />
      <Group id="rotor" objectRef={rotor}>
        <Box size={[2.8, 0.14, 0.32]} color="#FF922F" />
        <Box size={[0.32, 0.14, 2.8]} color="#FF922F" />
        <Sphere radius={0.29} color="#F5CD69" />
      </Group>
      <Group objectRef={rails}>
        <Box size={[0.12, 1.2, 0.18]} position={[-1.52, 0.07, 0]} color="#7BB2E6" />
        <Box size={[0.12, 1.2, 0.18]} position={[1.52, 0.07, 0]} color="#7BB2E6" />
      </Group>
      <Group objectRef={cover}>
        <Box size={[3.25, 0.13, 1.05]} position={[0, 0.73, 0]} color="#4389D9" />
      </Group>
      <If when={running()}><Drive report={n => degrees.set(n)} /></If>
    </Canvas3D>
    <View class="w-72 p-4 gap-3 bg-card border-l border-border">
      <Text class="text-lg font-semibold text-card-foreground">Rotor Test Rig</Text>
      <Text class="text-sm text-muted-foreground">{"Angle  " + degrees() + "°"}</Text>
      <Action primary label={running() ? "Pause Rotor" : "Start Rotor"} onPress={() => running.update(v => !v)} />
      <Action label={raised() ? "Lower Guard" : "Raise Guard"} onPress={lift} />
      <Action label="Reset Rig" onPress={reset} />
      <If when={!!fault()}><Text class="text-destructive">{fault()}</Text></If>
    </View>
  </View>;
}

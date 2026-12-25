import { mount, signal, Text, View } from "nsh";
import { Box, Canvas3D, createObjectRef, useScene, type ObjectHandle, type SceneRuntime } from "nsh-bevy";
import { Action } from "../src/ui";

function Fixture() {
  const ref = createObjectRef();
  const visible = signal(true), x = signal(0), status = signal("");
  let scene: SceneRuntime;
  let first: ObjectHandle;
  function Context() {
    scene = useScene();
    return null;
  }
  function edit() {
    const current = ref.current;
    if (!current || current !== scene.getObject("part")) throw new Error("Ref and lookup mismatch");
    first = current;
    scene.batch(() => {
      current.setTransform({ position: [1, 0, 0] });
      current.rotateY(0.5);
      x.set(2);
    });
    const target = current.getTransform();
    status.set(target.position[0] + "/" + target.rotation[1]);
  }
  function restore() {
    first.reset();
    status.set("x=" + first.getTransform().position[0]);
    visible.set(false);
  }
  function remount() {
    if (ref.current || scene.getObject("part")) throw new Error("Object still queryable after unmount");
    visible.set(true);
  }
  function check() {
    if (!ref.current || ref.current === first) throw new Error("Mounted ref was not updated");
    try { first.rotateY(1); } catch (e) {
      if (!(e instanceof Error) || !e.message.includes("unmounted")) throw e;
      status.set("new-rotation=" + ref.current.getTransform().rotation[1]);
      return;
    }
    throw new Error("Stale ref was still writable");
  }
  return <View class="flex-1 bg-background">
    <Canvas3D>
      <Context />
      <If when={visible()}><Box objectRef={ref} id="part" position={[x(), 0, 0]} /></If>
    </Canvas3D>
    <Text class="text-foreground">{status()}</Text>
    <Action label="Update" onPress={edit} />
    <Action label="Reset & Unmount" onPress={restore} />
    <Action label="Mount" onPress={remount} />
    <Action label="Check" onPress={check} />
  </View>;
}

mount(Fixture);

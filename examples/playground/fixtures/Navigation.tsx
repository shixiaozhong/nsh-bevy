import { mount, signal, Text, View } from "nsh";
import { Box, Camera3D, Canvas3D, createCameraController, Group, OrbitControls } from "nsh-bevy";
import { Action } from "../src/ui";

function Navigation() {
  const camera = createCameraController();
  const ortho = signal(false), side = signal(false), result = signal(""), events = signal("");
  const record = (name: string) => events.update(value => value + name + " ");
  async function check() {
    const center = camera.project([0, 0, 0]);
    if (!center) return result.set("Not projected");
    const pixel = [center[0], center[1]] as const;
    const [hit, hits, miss, ray] = await Promise.all([
      camera.raycast(pixel), camera.raycastAll(pixel), camera.raycast([-1, -1]),
      camera.raycast({ origin: [0, 0, -5], direction: [0, 0, 2] }),
    ]);
    const point = camera.unproject(center);
    if (hit?.id !== "front" || !hit.uv || hit.normal[2] < 0.99 || miss || ray?.id !== "back"
      || !point || Math.hypot(...point) > 0.001) return result.set("Unexpected query result " + JSON.stringify({ hit, miss, ray, point }));
    result.set((ortho() ? "ortho " : "perspective ") + hits.map(h => h.id).join("/"));
  }
  return <View class="flex-1 bg-background">
    <Canvas3D testID="viewport" camera={camera} onFault={e => result.set(e)}>
      <Camera3D position={side() ? [6, 0, 0] : [0, 0, 6]} projection={ortho() ? "orthographic" : "perspective"}
        height={5} fov={0.9} transition={{durationMs: 350}} />
      <OrbitControls />
      <Box id="back" position={[0, 0, -1]} />
      <Group onPointerDown={() => record("parent")}>
        <Box id="front" position={[0, 0, 1]}
          onPointerDown={e => { e.setPointerCapture(); record("down"); }}
          onPointerUp={e => { e.releasePointerCapture(); record("up"); }}
          onClick={() => record("click")} onContextMenu={() => record("menu")}
          onWheel={e => { e.stopPropagation(); record("wheel"); }}
          onDragStart={() => record("start")} onDragEnd={e => record(e.dragDelta[0] > 1 ? "dragged" : JSON.stringify([e.screen, e.position, e.dragDelta]))} />
      </Group>
    </Canvas3D>
    <Text class="text-foreground h-6">{result()}</Text>
    <Text class="text-foreground h-6">{events().trim()}</Text>
    <View class="flex-row gap-2">
      <Action label="Query" onPress={() => { check().catch(e => result.set(String(e))); }} />
      <Action label="Toggle Projection" onPress={() => ortho.update(v => !v)} />
      <Action label="Side View" onPress={() => side.set(true)} />
      <Action label="Focus" onPress={() => camera.focus("front")} />
      <Action label="Clear" onPress={() => events.set("")} />
    </View>
  </View>;
}
mount(Navigation);

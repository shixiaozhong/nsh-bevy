import { mount, signal, Text, View } from "nsh";
import { Box, Camera3D, Canvas3D, createCameraController, Group, OrbitControls } from "nsh-bevy";
import { Action } from "../src/ui";

function Navigation() {
  const camera = createCameraController();
  const ortho = signal(false), side = signal(false), result = signal(""), events = signal("");
  const record = (name: string) => events.update(value => value + name + " ");
  async function check() {
    const center = camera.project([0, 0, 0]);
    if (!center) return result.set("未投影");
    const pixel = [center[0], center[1]] as const;
    const [hit, hits, miss, ray] = await Promise.all([
      camera.raycast(pixel), camera.raycastAll(pixel), camera.raycast([-1, -1]),
      camera.raycast({ origin: [0, 0, -5], direction: [0, 0, 2] }),
    ]);
    const point = camera.unproject(center);
    if (hit?.id !== "front" || !hit.uv || hit.normal[2] < 0.99 || miss || ray?.id !== "back"
      || !point || Math.hypot(...point) > 0.001) return result.set("查询结果异常 " + JSON.stringify({ hit, miss, ray, point }));
    result.set((ortho() ? "正交 " : "透视 ") + hits.map(h => h.id).join("/"));
  }
  return <View class="flex-1 bg-background">
    <Canvas3D testID="viewport" camera={camera} onFault={e => result.set(e)}>
      <Camera3D position={side() ? [6, 0, 0] : [0, 0, 6]} projection={ortho() ? "orthographic" : "perspective"}
        height={5} fov={0.9} transition={{durationMs: 350}} />
      <OrbitControls />
      <Box id="back" position={[0, 0, -1]} />
      <Group onPointerDown={() => record("父")}>
        <Box id="front" position={[0, 0, 1]}
          onPointerDown={e => { e.setPointerCapture(); record("按下"); }}
          onPointerUp={e => { e.releasePointerCapture(); record("释放"); }}
          onClick={() => record("点击")} onContextMenu={() => record("菜单")}
          onWheel={e => { e.stopPropagation(); record("滚轮"); }}
          onDragStart={() => record("开始")} onDragEnd={e => record(e.dragDelta[0] > 1 ? "移出" : JSON.stringify([e.screen, e.position, e.dragDelta]))} />
      </Group>
    </Canvas3D>
    <Text class="text-foreground">{result()}</Text>
    <Text class="text-foreground">{events().trim()}</Text>
    <View class="flex-row gap-2">
      <Action label="查询" onPress={() => { check().catch(e => result.set(String(e))); }} />
      <Action label="切换投影" onPress={() => ortho.update(v => !v)} />
      <Action label="侧视" onPress={() => side.set(true)} />
      <Action label="聚焦" onPress={() => camera.focus("front")} />
      <Action label="清除" onPress={() => events.set("")} />
    </View>
  </View>;
}
mount(Navigation);

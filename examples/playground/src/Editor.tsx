import { reduceMotion, signal, Text, View } from "nsh";
import { Box, Camera3D, Canvas3D, OrbitControls, TransformControls, adjustTransform,
  type PointerEvent3D, type TransformValue, type TransformMode } from "nsh-bevy";
import { Action, Choices } from "./ui";

const initial: TransformValue = {position:[0,0,0],rotation:[0,0,0],scale:[1,1,1]};
const modes: TransformMode[] = ["translate","rotate","scale"];
export function Editor() {
  const value = signal(initial), mode = signal(0), snap = signal(true), axis = signal(0);
  const dragging = signal(false), status = signal("Drag a colored axis handle");
  const view = signal(0);
  let base = initial;
  function slide({ dragDelta: [x, y, z] }: PointerEvent3D) {
    const [a, b, c] = base.position;
    value.set({ ...base, position: [a + x, b + y, c + z] });
  }
  const step = () => [0.25, Math.PI/12, 0.1][mode()];
  const move = (k:number) => {
    const next = adjustTransform(value(),modes[mode()],axis() as 0|1|2,step()*k,snap()?step():0);
    value.set(next); status.set("Adjusted");
  };
  const row = (v:readonly number[]) => v.map(n => n.toFixed(2)).join("   ");
  return <View class="flex-1 flex-row">
    <Canvas3D testID="editor-view" reset={view()} onFault={e => status.set(e)}>
      <Camera3D position={view() === 2 ? [0,0,6] : [3,2.6,5]}
        projection={view() ? "orthographic" : "perspective"} height={4.8}
        transition={reduceMotion() ? undefined : {durationMs:420}} />
      <OrbitControls enabled={!dragging()} />
      <Box id="part" size={[1.5,1,1.16]} color="#397DDE" position={value().position} rotation={value().rotation} scale={value().scale}
        onDragStart={mode() === 0 ? () => { base = value(); status.set("Plane dragging"); } : undefined}
        onDrag={mode() === 0 ? slide : undefined}
        onDragEnd={mode() === 0 ? e => { slide(e); status.set("Plane drag complete"); } : undefined} />
      <TransformControls value={value()} mode={modes[mode()]} snap={snap()?step():0} size={1.55}
        onChange={v => value.set(v)} onCommit={() => status.set("Drag complete")} onDragging={v => dragging.set(v)} />
    </Canvas3D>
    <View class="w-72 p-4 gap-2 bg-card border-l border-border">
      <Choices title="Camera" options={["Perspective","Orthographic","Front"]} value={view()} change={v => view.set(v)} />
      <Choices title="Transform" options={["Translate","Rotate","Scale"]} value={mode()} change={v => mode.set(v)} />
      <Choices title="Nudge Axis" options={["X Axis","Y Axis","Z Axis"]} value={axis()} change={v => axis.set(v)} />
      <View class="flex-row gap-2">
        <View class="flex-1"><Action label="Decrease" onPress={() => move(-1)} /></View>
        <View class="flex-1"><Action label="Increase" onPress={() => move(1)} /></View>
      </View>
      <Action label={snap()?"Disable Snap":"Enable Snap"} onPress={() => snap.update(v => !v)} />
      <Text class="text-card-foreground">{"Position   "+row(value().position)}</Text>
      <Text class="text-card-foreground">{"Rotation   "+row(value().rotation)}</Text>
      <Text class="text-card-foreground">{"Scale   "+row(value().scale)}</Text>
      <Action label="Reset Transform" onPress={() => value.set(initial)} />
      <Text class="text-sm text-muted-foreground">{status()}</Text>
    </View>
  </View>;
}

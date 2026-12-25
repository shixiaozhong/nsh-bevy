import { mount, signal, Text, View } from "nsh";
import { Box, Camera3D, Canvas3D, Group, Sphere } from "nsh-bevy";
import { Action } from "../src/ui";

function Picking() {
  const transparent = signal(false);
  const result = signal("");
  const ready = signal("");
  return (
    <View class="flex-1 bg-background">
      <Canvas3D testID="pick" onPointerMissed={() => result.set("miss")}
        onFault={(error) => ready.set(error)}
        onRendered={(frame) => ready.set(frame.backend + (transparent() ? "/back" : "/front"))}>
        <Camera3D position={[0, 0, 6]} />
        <Group id="group" onClick={(e) => result.set(e.id + "/" + e.currentTargetId)}>
          <Box id="back" position={[0, 0, -1]} color="#2CA2F9" />
          <Sphere id="front" position={[0, 0, 1]} material={{ color: "#BC4528", opacity: transparent() ? 0 : 0.5 }}
            onClick={(e) => {
              e.stopPropagation();
              result.set([e.id, e.currentTargetId, e.position[2].toFixed(1), e.distance.toFixed(1)].join("/"));
            }} />
        </Group>
      </Canvas3D>
      <Text class="text-foreground">{ready()}</Text>
      <Text class="text-foreground">{result()}</Text>
      <Action label="Hide Front" onPress={() => transparent.set(true)} />
    </View>
  );
}

mount(Picking);

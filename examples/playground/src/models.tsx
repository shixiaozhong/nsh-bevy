import { signal } from "nsh";
import { Box, Group, Sphere, StandardMaterial, type Vec3 } from "nsh-bevy";

export const palettes = [
  ["#215CF2", "#26A1FF", "#6ED9FF", "#FF6E17"],
  ["#AB2952", "#FF653C", "#FFBC5B", "#59ECDB"],
  ["#196E69", "#30C69F", "#A4EFCA", "#FDCC57"],
];

interface ModelProps { colors: string[] }

const cells = Array.from({ length: 27 }, (_, i) => ({
  position: [i % 3 - 1, Math.floor(i / 3) % 3 - 1, Math.floor(i / 9) - 1] as Vec3,
  layer: i === 26 ? 3 : Math.floor(i / 3) % 3,
}));

export function Cube(props: ModelProps) {
  return (
    <Each of={cells}>{(cell) => (
      <Box position={cell().position} size={[0.91, 0.91, 0.91]} color={props.colors[cell().layer]} />
    )}</Each>
  );
}

const orbit = Array.from({ length: 24 }, (_, i) => {
  const angle = (i % 12) * Math.PI / 6;
  const x = 2.18 * Math.cos(angle);
  const y = 2.18 * Math.sin(angle);
  return {
    position: (i < 12 ? [x, 0, y] : [y * 0.36, x, y * 0.93]) as Vec3,
    radius: i % 6 === 0 ? 0.27 : 0.12,
    layer: i < 12 ? 1 : 2,
  };
});

export function Orbit(props: ModelProps) {
  return (
    <>
      <Sphere radius={1.06} color={props.colors[3]} />
      <Each of={orbit}>{(dot) => (
        <Sphere position={dot().position} radius={dot().radius} color={props.colors[dot().layer]} />
      )}</Each>
    </>
  );
}

const columns = Array.from({ length: 49 }, (_, i) => {
  const x = i % 7 - 3;
  const z = Math.floor(i / 7) - 3;
  const height = 0.4 + 2.8 * Math.exp(-(x * x + z * z) / 5);
  return {
    position: [x * 0.55, height / 2 - 1.45, z * 0.55] as Vec3,
    size: [0.46, height, 0.46] as Vec3,
    layer: Math.floor(height),
  };
});

export function Peaks(props: ModelProps) {
  return (
    <Each of={columns}>{(bar) => (
      <Box position={bar().position} size={bar().size} color={props.colors[bar().layer]} />
    )}</Each>
  );
}

const units = ["P-01", "P-02", "P-03"];
const vents = [0, 1, 2, 3];

export function Equipment(props: ModelProps & {
  finish: number;
  selected: string;
  select: (name: string) => void;
}) {
  const hover = signal("");
  return (
    <Group rotation={[0, 0.32, 0]}>
      <Each of={units}>{(name, i) => (
        <Group id={name()} position={[(i() - 1) * 1.57, 0, 0]}
          onPointerEnter={(e) => hover.set(e.currentTargetId)}
          onPointerLeave={() => hover.set("")}
          onClick={(e) => props.select(e.currentTargetId)}>
          <Box size={[1.42, 2.8, 1.25]}>
            <StandardMaterial color={props.colors[props.selected === name() ? 3 : i()]}
              metalness={props.finish === 1 ? 0.88 : 0.12}
              roughness={props.finish === 0 ? 0.78 : 0.2}
              opacity={props.finish === 2 ? 0.4 : 1}
              emissive={hover() === name() ? "#484E54" : props.selected === name() ? "#602509" : "#091425"} />
          </Box>
          <Box position={[0, -1.48, 0]} size={[1.3, 0.16, 1.14]} color="#192438" />
          <Box position={[0, 1.46, 0]} size={[1.24, 0.12, 1.06]} color="#566882" />
          <Box position={[0, 0.7, 0.65]} size={[1.16, 0.64, 0.08]} color="#08172A" />
          <Sphere position={[-0.3, 0.7, 0.73]} radius={0.14}
            material={{ color: "#37F3CE", emissive: props.selected === name() ? "#FFFFB4" : "#15BE8B" }} />
          <Box position={[0.18, 0.7, 0.71]} size={[0.47, 0.08, 0.05]} color="#AEF8ED" />
          <Each of={vents}>{(n) => (
            <Box position={[0, -0.53 - n() * 0.16, 0.64]} size={[0.94, 0.056, 0.032]} color="#162339" />
          )}</Each>
        </Group>
      )}</Each>
    </Group>
  );
}

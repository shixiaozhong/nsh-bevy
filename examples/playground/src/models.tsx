import { Box, Sphere, type Vec3 } from "nsh-bevy";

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

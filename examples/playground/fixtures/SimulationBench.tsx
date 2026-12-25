import { mount, signal, Text, View } from "nsh";
import {
  Box, Camera3D, Canvas3D, ParticleEmitter, Physics, RigidBody, Sphere, Text3D,
  type PerformanceStats,
} from "nsh-bevy";

function SimulationBench() {
  const run = signal(1), results = signal<string[]>([]), error = signal("");
  const balls = Array.from({length: 24}, (_, i) => i);
  function record(s: PerformanceStats) {
    if (run() !== s.run) return;
    const sample = {
      run: s.run, frames: s.frames, fps: s.fps, cpu: s.cpuMs, p95: s.p95Ms, gpuSpan: s.gpuSpanMs,
      images: s.images, materials: s.materials, entities: s.entities,
    };
    results.update(list => [...list, JSON.stringify(sample)]);
    run.set(s.run === 6 ? 0 : s.run + 1);
  }
  return <View class="flex-1">
    <Canvas3D benchmark={run() ? { run: run(), warmup: 12, frames: 60 } : undefined}
      onBenchmark={record} onFault={e => error.set(e)}>
      <Camera3D position={[0, 0, 7]} />
      <Text3D text="NSH" height={0.5} position={[0, 2, 0]} />
      <Physics paused={run() === 1 || run() === 4 || run() === 6}>
        <RigidBody type="fixed" position={[0, -2, 0]} size={[7, 0.2, 3]}>
          <Box size={[7, 0.2, 3]} />
        </RigidBody>
        <Each of={balls}>{i => (
          <RigidBody radius={0.16} restitution={0.8} reset={run()}
            position={[(i() % 8 - 3.5) * 0.52, Math.floor(i() / 8) * 0.47, 0]}>
            <Sphere radius={0.16} />
          </RigidBody>
        )}</Each>
      </Physics>
      <If when={run() === 3 || run() === 5}>
        <ParticleEmitter loop count={1024} lifetime={0.5} radius={1.3} />
      </If>
    </Canvas3D>
    <If when={run() === 0}>
      <Text>Sampling complete</Text>
      <Each of={results()}>{s => <Text>{s()}</Text>}</Each>
    </If>
    <Text>{error()}</Text>
  </View>;
}

mount(SimulationBench);

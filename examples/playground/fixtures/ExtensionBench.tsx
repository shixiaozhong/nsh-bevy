import { mount, signal, Text, View } from "nsh";
import {
  Box, Camera3D, Canvas3D, NativeComponent, PostProcess, RenderTexture, ShaderMaterial, Sphere,
  type PerformanceStats,
} from "nsh-bevy";

function ExtensionBench() {
  const run = signal(1), results = signal<string[]>([]), error = signal("");
  function record(s: PerformanceStats) {
    if (run() !== s.run) return;
    const sample = {
      run: s.run, frames: s.frames, fps: s.fps, cpu: s.cpuMs, p95: s.p95Ms, gpuSpan: s.gpuSpanMs,
      images: s.images, materials: s.materials, entities: s.entities,
    };
    results.update(list => [...list, JSON.stringify(sample)]);
    run.set(s.run === 4 ? 0 : s.run + 1);
  }
  return <View class="flex-1">
    <Canvas3D benchmark={run() ? { run: run(), warmup: 12, frames: 60 } : undefined}
      onBenchmark={record} onFault={e => error.set(e)}>
      <Camera3D position={[0, 0, 7]} />
      <NativeComponent name="turntable" params={{ angle: 0.4 }}>
        <Sphere position={[-1, 0, 0]} radius={0.86}>
          <If when={run() === 2 || run() === 3}>
            <ShaderMaterial name="bands" uniforms={{ color: "#1B5F89", accent: "#6CF1D1", frequency: 5 }} />
          </If>
        </Sphere>
      </NativeComponent>
      <Box position={[1.3, 0, 0]} size={[1.9, 1.9, 0.1]}>
        <If when={run() === 3}><RenderTexture position={[0, 1, 4]} /></If>
      </Box>
      <If when={run() === 3}>
        <PostProcess name="duotone" uniforms={{ dark: "#21163A", light: "#FFB477", strength: 1 }} />
      </If>
    </Canvas3D>
    <If when={run() === 0}>
      <Text>Sampling complete</Text>
      <Each of={results()}>{s => <Text>{s()}</Text>}</Each>
    </If>
    <Text>{error()}</Text>
  </View>;
}

mount(ExtensionBench);

import { batch, Scroll, signal, Text, View } from "nsh";
import { Camera3D, Canvas3D, DirectionalLight, Instances, OrbitControls,
  type Benchmark, type PerformanceStats, type Vec3 } from "nsh-bevy";
import { Action, Choices } from "./ui";

const counts = [1000, 10000, 50000];
function terrain(count: number): Vec3[] {
  const step = 7 / Math.sqrt(count);
  return Array.from({ length: count }, (_, i) => {
    const angle = i * 2.39996323;
    const r = Math.sqrt(i) * step * 0.54;
    const y = Math.sin(r * 4 + Math.sin(angle * 3) * r * 0.55) * 0.38 - r * 0.19;
    return [r * Math.cos(angle), y, r * Math.sin(angle)] as Vec3;
  });
}

function Metric(props: { label: string; value: string }) {
  return (
    <View class="flex-row items-center gap-2">
      <Text class="flex-1 text-sm text-muted-foreground">{props.label}</Text>
      <Text class="text-sm font-medium text-foreground">{props.value}</Text>
    </View>
  );
}

export function Lab(props: { close: () => void }) {
  const level = signal(0);
  const data = signal(terrain(counts[0]));
  const mode = signal(0);
  const orange = signal(false);
  const picked = signal(-1);
  const live = signal<PerformanceStats | undefined>(undefined);
  const result = signal<PerformanceStats | undefined>(undefined);
  const command = signal<Benchmark | undefined>(undefined);
  const error = signal("");
  const stats = () => result() ?? live();
  const width = () => 4.7 / Math.sqrt(counts[level()]);
  let run = 0;
  function edit(change: () => void) {
    batch(() => {
      command.set(undefined);
      result.set(undefined);
      picked.set(-1);
      change();
    });
  }
  function changeCount(i: number) {
    edit(() => {
      level.set(i);
      data.set(i < 0 ? [] : terrain(counts[i]));
    });
  }
  function measure() {
    if (command()) { command.set(undefined); return; }
    result.set(undefined);
    command.set({ run: ++run, frames: 30, warmup: 5 });
  }
  const samples = () => stats()?.cpuSamplesMs ?? [];
  const peak = () => Math.max(1, ...samples());
  const ms = (value?: number | null) => value == null ? "—" : value.toFixed(2) + " ms";
  return (
    <View class="flex-1 flex-row bg-background">
      <View class="flex-1">
        <Canvas3D testID="lab" renderMode={mode() ? "always" : "demand"}
          onStats={s => live.set(s)} benchmark={command()}
          onBenchmark={s => {
            if (command()?.run === s.run) { result.set(s); command.set(undefined); }
          }}
          onFault={e => { error.set(e); command.set(undefined); }}
          onRendered={() => error.set("")} onPointerMissed={() => picked.set(-1)}>
          <Camera3D position={[4.7, 5.3, 7.6]} />
          <OrbitControls minDistance={2} maxDistance={24} />
          <DirectionalLight position={[-4, 7, 3]} illuminance={5200} />
          <If when={level() >= 0}>
            <Instances positions={data()} color={orange() ? "#FF853E" : "#36CDBE"}
              size={[width(), width() * 1.6, width()]} onClick={e => picked.set(e.instanceIndex ?? -1)} />
          </If>
        </Canvas3D>
        <View class="flex-row items-center gap-3 p-4">
          <Text class="flex-1 text-sm text-foreground">{error() || (picked() < 0 ? "点击实例测量拾取耗时" : "实例 " + picked())}</Text>
          <Text class="text-sm text-muted-foreground">{live()?.pickUs == null ? "尚未拾取" : "最近拾取  " + live()!.pickUs!.toFixed(1) + " μs"}</Text>
        </View>
      </View>
      <View class="w-80 border-l border-border bg-card p-4 gap-3">
        <View class="flex-row items-center">
          <Text class="flex-1 text-xl font-semibold text-card-foreground">性能实验室</Text>
          <Text class="text-sm text-muted-foreground">{command() ? "采样中" : result() ? "30 帧结果" : live()?.idle ? "已休眠" : "实时监控"}</Text>
        </View>
        <Text class="text-xs text-muted-foreground">{stats()?.adapter ?? "正在读取设备信息…"}</Text>
        <Scroll class="flex-1">
          <View class="gap-3">
            <View class="bg-muted rounded-lg p-3 gap-2">
              <Metric label="渲染速率" value={!stats() || stats()?.idle ? "—" : stats()!.fps.toFixed(1) + " FPS"} />
              <Metric label="CPU 均值 / P95" value={ms(stats()?.cpuMs) + " / " + ms(stats()?.p95Ms)} />
              <Metric label="GPU 队列区间" value={ms(stats()?.gpuSpanMs)} />
            </View>
            <View class="gap-1">
              <View class="flex-row items-center">
                <Text class="flex-1 text-xs text-muted-foreground">CPU 帧耗时 · 最近 {samples().length} 帧</Text>
                <Text class="text-xs text-muted-foreground">峰值 {ms(samples().length ? Math.max(...samples()) : null)}</Text>
              </View>
              <View class="flex-row items-end h-9 gap-1">
                <Each of={samples()}>{sample => (
                  <View class="flex-1 bg-primary rounded-sm" style={{ height: Math.max(2, 36 * sample() / peak()) }} />
                )}</Each>
                <If when={samples().length < 30}><View style={{ flexGrow: 30 - samples().length }} /></If>
              </View>
            </View>
            <Metric label="实例 / 材质 / 网格" value={live() ? [live()!.instances, live()!.materials, live()!.meshes].join(" / ") : "—"} />
            <Metric label={live()?.full ? "全量同步" : "增量同步"} value={ms(live()?.syncMs)} />
            <Metric label="最近传输" value={live() ? live()!.changedNodes + " 节点 · " + live()!.positionsSent + " 坐标" : "—"} />
            <Choices title="实例规模" options={["1 千", "1 万", "5 万"]} value={level()} change={changeCount} />
            <Choices title="渲染模式" options={["按需", "持续"]} value={mode()} change={i => edit(() => mode.set(i))} />
            <View class="flex-row gap-2">
              <View class="flex-1"><Action label="切换材质" onPress={() => edit(() => orange.update(v => !v))} /></View>
              <View class="flex-1"><Action label={level() < 0 ? "恢复实例" : "释放实例"} onPress={() => changeCount(level() < 0 ? 0 : -1)} /></View>
            </View>
            <Action primary label={command() ? "停止测试" : "预热 5 帧，测试 30 帧"} onPress={measure} />
          </View>
        </Scroll>
        <Action label="返回场景" onPress={props.close} />
      </View>
    </View>
  );
}

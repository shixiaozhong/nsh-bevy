import { open, test } from "nsh/test";

test("采样暂停、24 个动态刚体、叠加粒子与卸载后的状态", async () => {
  const app = await open("./fixtures/SimulationBench.tsx", { width: 960, height: 640 });
  await app.waitFor("采样完成", { timeout: 30000 });
  const samples = app.texts().filter(t => t.startsWith('{"run":')).map(t => JSON.parse(t));
  if (samples.length !== 6 || samples.some((s, i) => s.run !== i + 1 || s.frames !== 60 || !(s.fps > 0))) {
    throw new Error("模拟采样不完整 " + JSON.stringify(samples));
  }
  for (const s of samples) console.log("SimulationBench", JSON.stringify(s));
  const [paused, , active, restored, again, final] = samples;
  if (active.entities <= paused.entities || restored.entities !== paused.entities ||
      again.entities !== active.entities || final.entities !== paused.entities || final.images !== restored.images) {
    throw new Error("再次装卸粒子后资源数量异常 " + JSON.stringify(samples));
  }
});

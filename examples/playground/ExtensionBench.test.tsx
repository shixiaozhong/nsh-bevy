import { open, test } from "nsh/test";

test("同一画布依次采样标准材质、条纹、离屏与后处理、卸载后状态", async () => {
  const app = await open("./fixtures/ExtensionBench.tsx", { width: 960, height: 640 });
  await app.waitFor("采样完成", { timeout: 30000 });
  const samples = app.texts().filter(t => t.startsWith('{"run":')).map(t => JSON.parse(t));
  if (samples.length !== 4 || samples.some((s, i) => s.run !== i + 1 || s.frames !== 60 || !(s.fps > 0))) {
    throw new Error("采样不完整 " + JSON.stringify(samples));
  }
  for (const s of samples) console.log("ExtensionBench", JSON.stringify(s));
  const [base, , active, restored] = samples;
  if (active.images <= base.images || restored.images !== base.images || restored.materials !== base.materials) {
    throw new Error("离屏图像或材质未按预期分配和释放");
  }
});

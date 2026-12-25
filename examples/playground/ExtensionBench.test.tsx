import { open, test } from "nsh/test";

test("benchmark standard material, bands, render texture with post-process, and cleanup", async () => {
  const app = await open("./fixtures/ExtensionBench.tsx", { width: 960, height: 640 });
  await app.waitFor("Sampling complete", { timeout: 30000 });
  const samples = app.texts().filter(t => t.startsWith('{"run":')).map(t => JSON.parse(t));
  if (samples.length !== 4 || samples.some((s, i) => s.run !== i + 1 || s.frames !== 60 || !(s.fps > 0))) {
    throw new Error("Incomplete samples " + JSON.stringify(samples));
  }
  for (const s of samples) console.log("ExtensionBench", JSON.stringify(s));
  const [base, , active, restored] = samples;
  if (active.images <= base.images || restored.images !== base.images || restored.materials !== base.materials) {
    throw new Error("Offscreen images or materials were not allocated and released as expected");
  }
});

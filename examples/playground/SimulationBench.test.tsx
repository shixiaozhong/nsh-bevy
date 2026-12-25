import { open, test } from "nsh/test";

test("benchmark paused physics, 24 dynamic bodies, particles, and cleanup", async () => {
  const app = await open("./fixtures/SimulationBench.tsx", { width: 960, height: 640 });
  await app.waitFor("Sampling complete", { timeout: 30000 });
  const samples = app.texts().filter(t => t.startsWith('{"run":')).map(t => JSON.parse(t));
  if (samples.length !== 6 || samples.some((s, i) => s.run !== i + 1 || s.frames !== 60 || !(s.fps > 0))) {
    throw new Error("Incomplete simulation samples " + JSON.stringify(samples));
  }
  for (const s of samples) console.log("SimulationBench", JSON.stringify(s));
  const [paused, , active, restored, again, final] = samples;
  if (active.entities <= paused.entities || restored.entities !== paused.entities ||
      again.entities !== active.entities || final.entities !== paused.entities || final.images !== restored.images) {
    throw new Error("Unexpected resource counts after toggling particles " + JSON.stringify(samples));
  }
});

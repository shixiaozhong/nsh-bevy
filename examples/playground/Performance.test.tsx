import { open, test } from "nsh/test";

test("lab traces material deltas, finite sampling and batch release", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const ready = (text: string) => app.waitUntil(() => app.texts().some(t => t.includes(text)), { timeout: 30000 });
  const shot = async (name: string) => {
    await app.wait(250);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  await app.press("Performance Lab");
  await ready("1000 / ");
  await app.press("10K");
  await ready("10000 / ");
  await app.press("lab");
  await ready("Last pick");
  await app.press("Swap Material");
  await shot("lab-sync");
  await ready("1 nodes · 0 positions");
  await app.press("Warmup 5, Measure 30 Frames");
  await ready("30-frame result");
  await shot("lab-result");
  console.log("Lab", app.texts().join(" | "));
  await app.press("Release Instances");
  await ready("Restore Instances");
  await app.waitUntil(() => app.texts().some(t => t.startsWith("0 / ")), { timeout: 15000 });
  await shot("lab-empty");
  await app.press("Restore Instances");
  await ready("1000 / ");
  await app.press("Continuous");
  await ready("FPS");
  await app.press("On Demand");
  await ready("Idle");
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
});

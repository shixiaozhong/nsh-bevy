import { open, test } from "nsh/test";

test("runtime refs, per-frame rotation, native tweens, and remounting", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const angle = () => app.texts().find(t => t.startsWith("Angle"));
  const spin = async () => {
    await app.press("Start Rotor");
    await app.waitUntil(() => /  [1-9]/.test(angle() ?? ""), { timeout: 5000 });
  };
  await app.press("App Studio");
  await app.press("Runtime");
  await app.waitFor("Angle  0°");
  await spin();
  await app.press("Raise Guard");
  await app.wait(800);
  await app.press("Pause Rotor");
  const frozen = angle();
  await app.wait(300);
  if (angle() !== frozen) throw new Error("Frame callback continued after pause");
  await app.window("main").screenshot(".nsh/runtime-raised.png");
  await app.press("Lower Guard");
  await app.wait(800);
  await app.window("main").screenshot(".nsh/runtime-lowered.png");
  await app.press("Reset Rig");
  await app.waitFor("Angle  0°");
  await app.setColorScheme("dark");
  await app.hover("Start Rotor");
  await app.wait(300);
  await app.window("main").screenshot(".nsh/runtime-dark.png");
  await spin();
  await app.press("Digital Twin");
  await app.press("Runtime");
  await app.waitFor("Angle  0°");
  await spin();
});

test("batched updates, latest prop restore, and stale ref isolation", async () => {
  const app = await open("./fixtures/RuntimeRefs.tsx", { width: 800, height: 600 });
  await app.press("Update");
  await app.waitFor("1/0.5");
  await app.press("Reset & Unmount");
  await app.waitFor("x=2");
  await app.press("Mount");
  await app.press("Check");
  await app.waitFor("new-rotation=0");
});

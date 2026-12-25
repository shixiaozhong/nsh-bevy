import { open, test } from "nsh/test";

test("batch grows to ten thousand, picks center, recolors and shrinks", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const backend = /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu) · 1 batch · /;
  const ready = (count: number) => app.waitUntil(
    () => app.texts().some((t) => backend.test(t) && t.endsWith(" · " + count + " instances")),
    { timeout: 20000 },
  );
  const shot = async (file: string) => {
    await app.wait(400);
    await app.window("main").screenshot(".nsh/" + file + ".png");
  };
  await app.press("Batched Field");
  await ready(256);
  await app.press("field");
  await app.waitFor("Instance Index 136");
  await app.press("2500");
  await ready(2500);
  await app.press("10000");
  await ready(10000);
  await app.press("field");
  await app.waitFor("Instance Index 5050");
  await shot("field-blue");
  await app.press("Pine");
  await app.setColorScheme("dark");
  await shot("field-green");
  await app.press("Spin Array");
  await app.wait(500);
  await app.press("Stop Rotation");
  await shot("field-turn");
  await app.press("256");
  await ready(256);
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
});

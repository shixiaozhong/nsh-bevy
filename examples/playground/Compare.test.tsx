import { open, test } from "nsh/test";

test("independent cameras, native rebuild and remount", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const ready = (side: string, n: number) => app.waitUntil(
    () => app.texts().includes(side + " ready · " + n), { timeout: 30000 });
  const shot = async (name: string) => {
    await app.wait(480);
    await app.window("main").screenshot(".nsh/dual-" + name + ".png");
  };
  await app.setColorScheme("light");
  await shot("home");
  await app.press("Dual Canvas");
  await ready("Left", 1);
  await ready("Right", 1);
  await shot("start");
  await app.hover("Focus Left Motor");
  await shot("hover");
  await app.press("Focus Left Motor");
  await shot("focus");
  await app.press("Rebuild Left");
  await ready("Left", 2);
  await ready("Right", 1);
  await shot("recovered");
  await app.press("Reset Left");
  await shot("reset");
  await app.press("Hide Right");
  await app.waitFor("Show Right");
  await shot("single");
  await app.press("Show Right");
  await ready("Right", 1);
  await app.setColorScheme("dark");
  await shot("dark");
  await app.press("Rebuild Right");
  await ready("Right", 2);
  await ready("Left", 2);
  await shot("both");
  await app.keyboard.press("Tab");
  await shot("keyboard");
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
  await shot("home-dark");
});

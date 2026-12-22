import { open, test } from "nsh/test";

test("independent cameras, native rebuild and remount", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const ready = (side: string, n: number) => app.waitUntil(
    () => app.texts().includes(side + "侧就绪 · " + n), { timeout: 30000 });
  const shot = async (name: string) => {
    await app.wait(480);
    await app.window("main").screenshot(".nsh/dual-" + name + ".png");
  };
  await app.setColorScheme("light");
  await shot("home");
  await app.press("双画布对比");
  await ready("左", 1);
  await ready("右", 1);
  await shot("start");
  await app.hover("聚焦左侧电机");
  await shot("hover");
  await app.press("聚焦左侧电机");
  await shot("focus");
  await app.press("重建左侧");
  await ready("左", 2);
  await ready("右", 1);
  await shot("recovered");
  await app.press("复位左侧");
  await shot("reset");
  await app.press("收起右侧");
  await app.waitFor("显示右侧");
  await shot("single");
  await app.press("显示右侧");
  await ready("右", 1);
  await app.setColorScheme("dark");
  await shot("dark");
  await app.press("重建右侧");
  await ready("右", 2);
  await ready("左", 2);
  await shot("both");
  await app.keyboard.press("Tab");
  await shot("keyboard");
  await app.press("返回场景");
  await app.waitFor("场景控制");
  await shot("home-dark");
});

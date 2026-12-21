import { open, test } from "nsh/test";

test("Windows GLB loads while paused, transforms, and unmounts", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const capture = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  const ready = (count: number) => app.waitUntil(
    () => app.texts().some((s) => s.startsWith("Dx12") && s.endsWith(" " + count + " 个实体")),
    { timeout: 15000 },
  );
  if (app.count("暂停旋转")) await app.press("暂停旋转");
  await ready(27);
  await app.press("飞船");
  await ready(3);
  await capture("glb");
  await app.press("倾斜");
  await capture("glb-tilt");
  await app.press("缩小");
  await app.setColorScheme("dark");
  await capture("glb-small");
  await app.press("星轨");
  await ready(25);
  await app.press("飞船");
  await ready(3);
  await app.press("原始");
  await capture("glb-reloaded");
});

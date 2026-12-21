import { open, test } from "nsh/test";

test("Windows GLB lifecycle and equipment selection with three finishes", async () => {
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
  await app.press("设备");
  await ready(30);
  await capture("devices");
  await app.hover("canvas");
  await capture("devices-hover");
  await app.press("canvas");
  await capture("devices-selected");
  await app.waitFor("已选 P-02");
  await app.press("金属");
  await capture("devices-metal");
  await app.press("半透明");
  await capture("devices-alpha");
  await app.press("canvas", { position: { x: 15, y: 15 } });
  await app.waitFor("点击设备查看选中效果");
});

test("nearest hit, world coordinates, propagation and invisible material", async () => {
  const app = await open("./fixtures/Picking.tsx", { width: 680, height: 460 });
  await app.waitFor("Dx12/front");
  await app.press("pick");
  await app.waitFor("front/front/1.5/4.5");
  await app.press("隐藏前景");
  await app.waitFor("Dx12/back");
  await app.press("pick");
  await app.waitFor("back/group");
  await app.press("pick", { position: { x: 12, y: 12 } });
  await app.waitFor("miss");
});

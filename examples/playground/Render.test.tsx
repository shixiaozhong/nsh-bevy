import { open, test } from "nsh/test";

test("Windows GLB lifecycle and equipment selection with three finishes", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const capture = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  const ready = (count: number) => app.waitUntil(
    () => app.texts().some((s) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu)\b/.test(s) && s.endsWith(" " + count + " 个实体")),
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
  await app.waitUntil(() => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu)\/front$/.test(t)));
  await app.press("pick");
  await app.waitFor("front/front/1.5/4.5");
  await app.press("隐藏前景");
  await app.waitUntil(() => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu)\/back$/.test(t)));
  await app.press("pick");
  await app.waitFor("back/group");
  await app.press("pick", { position: { x: 12, y: 12 } });
  await app.waitFor("miss");
});

test("device tree, node overrides and camera framing", async () => {
  const app = await open("./App.tsx", { width: 1140, height: 720 });
  const shot = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  await app.press("三维设备查看器");
  await app.waitUntil(() => app.texts().includes("9 个节点"), { timeout: 15000 });
  await shot("pump");
  await app.hover("pump");
  await shot("pump-hover");
  await app.press("pump");
  await app.waitFor("聚焦零件");
  await shot("pump-picked");
  await app.hover("驱动电机");
  await app.press("驱动电机");
  await app.waitFor("Motor");
  await shot("pump-motor");
  await app.press("模拟告警");
  await app.waitFor("模拟告警中");
  await shot("pump-alarm");
  await app.press("解除告警");
  await app.press("抬起零件");
  await shot("pump-lift");
  await app.press("放回零件");
  await app.press("隐藏零件");
  await app.waitFor("已隐藏");
  await shot("pump-hide");
  await app.press("风扇罩");
  await app.waitFor("请先显示上级节点");
  await app.press("驱动电机");
  await app.press("显示零件");
  await app.press("出口法兰");
  await app.press("聚焦零件");
  await app.setColorScheme("dark");
  await shot("pump-focus");
  await app.press("全部还原");
  await app.setViewport(820, 604);
  await app.press("适配全部");
  await shot("pump-small");
  await app.press("接线盒");
  await shot("pump-small-selected");
  await app.press("返回场景");
  await app.waitFor("场景控制");
});

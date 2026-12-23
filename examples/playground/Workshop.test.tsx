import { open, test } from "nsh/test";

test("mesh geometry, PBR, HDR and line controls", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/surface-" + name + ".png");
    console.log(name, app.texts().slice(0, 3).join(" / "));
  };
  const waitStatus = (detail: string, timeout?: number) => app.waitUntil(
    () => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu) · /.test(t) && t.endsWith(" · " + detail)),
    timeout ? { timeout } : undefined,
  );
  await app.press("材质工坊");
  await waitStatus("4825 顶点 · 2 对象", 25000);
  await shot("weave");
  await app.hover("铜金属");
  await shot("hover");
  await app.press("铜金属");
  await shot("copper");
  await app.press("关闭");
  await shot("plain");
  await app.press("全景");
  await shot("sky");
  await app.press("蓝釉");
  await shot("blue");
  await app.press("开启发光");
  await shot("glow");
  await app.press("隐藏轨迹");
  await waitStatus("4825 顶点 · 1 对象");
  await shot("hidden");
  await app.press("圆环");
  await waitStatus("2425 顶点 · 1 对象");
  await app.setColorScheme("dark");
  await shot("ring");
  await app.keyboard.press("Tab");
  await shot("keyboard");
  await app.press("返回场景");
  await app.waitFor("场景控制");
});

import { open, test } from "nsh/test";

test("batch grows to ten thousand, picks center, recolors and shrinks", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const backend = /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu) · 1 批 · /;
  const ready = (count: number) => app.waitUntil(
    () => app.texts().some((t) => backend.test(t) && t.endsWith(" · " + count + " 个实例")),
    { timeout: 20000 },
  );
  const shot = async (file: string) => {
    await app.wait(400);
    await app.window("main").screenshot(".nsh/" + file + ".png");
  };
  await app.press("批量场景");
  await ready(256);
  await app.press("field");
  await app.waitFor("实例索引 136");
  await app.press("2500");
  await ready(2500);
  await app.press("10000");
  await ready(10000);
  await app.press("field");
  await app.waitFor("实例索引 5050");
  await shot("field-blue");
  await app.press("松绿");
  await app.setColorScheme("dark");
  await shot("field-green");
  await app.press("旋转阵列");
  await app.wait(500);
  await app.press("停止旋转");
  await shot("field-turn");
  await app.press("256");
  await ready(256);
  await app.press("返回场景");
  await app.waitFor("场景控制");
});

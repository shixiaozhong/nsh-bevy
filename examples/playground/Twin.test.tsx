import { open, test } from "nsh/test";

test("monitor projects controls and measures the pump", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const shot = async (name: string) => {
    await app.wait(550);
    await app.window("main").screenshot(".nsh/studio-" + name + ".png");
  };
  await app.press("应用实验室");
  await app.waitFor("泵组已连接");
  await shot("twin");
  console.log(app.texts().join("/"));
  await app.waitFor("出口压力");
  await app.press("电机告警");
  await app.waitFor("已定位驱动电机");
  await shot("focus");
  await app.press("测量");
  await app.waitFor("5320.00 mm");
  await app.waitFor("90.0°");
  await app.setColorScheme("dark");
  await shot("measure");
  await app.press("隐藏");
  await shot("hidden");
  await app.press("返回场景");
  await app.waitFor("场景控制");
});

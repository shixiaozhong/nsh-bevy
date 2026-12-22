import { open, test } from "nsh/test";

test("刚体碰撞与复位、粒子、文字拾取和场景调试", async () => {
  const app = await open("./App.tsx", { width: 1080, height: 760 });
  const shot = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/sim-" + name + ".png");
  };
  await app.setColorScheme("light");
  await app.press("应用实验室");
  await app.press("模拟");
  await shot("init");
  await app.waitFor("落球就绪", { timeout: 15000 });
  await shot("ready");
  await app.press("开始模拟");
  await app.waitFor("落球已休眠", { timeout: 18000 });
  await shot("rest");
  await app.press("开启粒子");
  await app.waitFor("火花");
  await shot("sparks");
  await shot("moving");
  await app.press("关闭粒子");
  await shot("off");
  await app.press("重置落球");
  await app.waitFor("落球就绪");
  await shot("reset");
  await app.press("simulation", {position: {x: 396, y: 120}});
  await app.waitFor("已选标题");
  await app.press("聚焦对象");
  await shot("focus");
  await app.press("恢复视角");
  await shot("wide");
});

import { open, test } from "nsh/test";

test("透视与正交射线、指针捕获和相机取景", async () => {
  const app = await open("./fixtures/Navigation.tsx", {width: 800, height: 600});
  const shot = async (name: string) => {
    await app.wait(650);
    await app.window("main").screenshot(".nsh/view-" + name + ".png");
  };
  await shot("perspective");
  await app.press("查询");
  await app.waitFor("透视 front/back");
  await app.press("切换投影");
  await shot("ortho");
  await app.press("查询");
  await app.waitFor("正交 front/back");
  await app.press("viewport");
  await app.waitUntil(() => app.texts().some(t => t.includes("按下 父") && t.includes("释放") && t.includes("点击")));
  await app.press("清除");
  await app.rightClick("viewport");
  await app.waitFor("菜单");
  // NSH 0.10.1 only injects wheel events on its non-GPU headless backend.
  await app.press("清除");
  await app.drag("viewport", { x: 200, y: 0 });
  await app.waitFor("按下 父 开始 移出 释放");
  await shot("drag");
  await app.press("侧视");
  await shot("side");
  await app.press("聚焦");
  await shot("focus");
});

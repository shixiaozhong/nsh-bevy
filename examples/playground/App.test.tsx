import { expect, open, test } from "nsh/test";

test("changing models, playback and reset", async () => {
  const app = await open("./App.tsx", { width: 1000, height: 634 });
  const initial = app.count("暂停旋转") ? "暂停旋转" : "开始旋转";
  await app.press(initial);
  await app.waitFor(initial === "暂停旋转" ? "开始旋转" : "暂停旋转");
  await app.press("星轨");
  expect(app.count("text:星轨")).toBe(2);
  await app.press("日落");
  await app.press("快速");
  await app.press("峰阵");
  expect(app.count("text:峰阵")).toBe(2);
  await app.press("飞船");
  expect(app.count("text:飞船")).toBe(2);
  await app.press("倾斜");
  await app.press("缩小");
  await app.press("重置场景");
  expect(app.count("text:魔方")).toBe(2);
  expect(app.count(initial)).toBe(1);
});

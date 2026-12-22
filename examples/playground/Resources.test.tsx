import { open, test } from "nsh/test";

test("预加载不实例化模型，单项更新保留网格、下标和拾取", async () => {
  const app = await open("./fixtures/Resources.tsx", { width: 800, height: 600 });
  const shot = (name: string) => app.window("main").screenshot(".nsh/resources-" + name + ".png");
  await app.setColorScheme("light");
  await app.waitFor("模型和纹理已就绪");
  await app.waitFor("对象 3 · 模型资源 1 · 实例 3 · 传输坐标 7");
  await app.press("查询位置");
  await app.waitFor("中心命中实例 1");
  await shot("base");
  await app.press("移动实例");
  await app.waitFor("对象 3 · 模型资源 1 · 实例 3 · 传输坐标 1");
  await app.press("查询位置");
  await app.waitFor("上方命中实例 1");
  await shot("moved");
  await app.press("还原实例");
  await app.waitFor("对象 3 · 模型资源 1 · 实例 3 · 传输坐标 0");
  await app.press("查询位置");
  await app.waitFor("中心命中实例 1");
  await shot("restored");
  // Mounting a model and changing a map together may coalesce into a full snapshot.
  const waitForObjects = (count: number) => app.waitUntil(() =>
    app.texts().some(t => t.startsWith("对象 " + count + " · 模型资源 1 · 实例 3 · ")));
  await app.press("应用资源");
  await waitForObjects(4);
  await shot("applied");
  await app.setColorScheme("dark");
  await app.wait(250);
  await shot("dark");
  await app.press("隐藏资源");
  await waitForObjects(3);
});

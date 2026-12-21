import { open, test } from "nsh/test";

test("lab traces material deltas, finite sampling and batch release", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const ready = (text: string) => app.waitUntil(() => app.texts().some(t => t.includes(text)), { timeout: 30000 });
  const shot = async (name: string) => {
    await app.wait(250);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  await app.press("性能实验室");
  await ready("1000 / ");
  await app.press("1 万");
  await ready("10000 / ");
  await app.press("lab");
  await ready("最近拾取");
  await app.press("切换材质");
  await shot("lab-sync");
  await ready("1 节点 · 0 坐标");
  await app.press("预热 5 帧，测试 30 帧");
  await ready("30 帧结果");
  await shot("lab-result");
  console.log("Lab", app.texts().join(" | "));
  await app.press("释放实例");
  await ready("恢复实例");
  await app.waitUntil(() => app.texts().some(t => t.startsWith("0 / ")), { timeout: 15000 });
  await shot("lab-empty");
  await app.press("恢复实例");
  await ready("1000 / ");
  await app.press("持续");
  await ready("FPS");
  await app.press("按需");
  await ready("已休眠");
  await app.press("返回场景");
  await app.waitFor("场景控制");
});

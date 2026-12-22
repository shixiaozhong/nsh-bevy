import { open, test } from "nsh/test";

test("animated glTF with directional shadows, local lights and helpers", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const shot = async (name: string) => {
    await app.wait(380);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  await app.press("灯光与动画");
  await app.waitUntil(() => app.texts().includes("Disassemble"), {timeout: 15000});
  await shot("studio");
  await app.press("播放拆装");
  await app.wait(1380);
  await app.press("暂停拆装");
  await shot("disassembled");
  await shot("paused");
  await app.press("定位 1 秒");
  await shot("seek");
  await shot("seek-still");
  await app.press("回到首帧");
  await shot("restarted");
  await app.press("关闭阴影");
  await shot("unshadowed");
  await app.press("隐藏参考线");
  await shot("plain");
  await app.press("点光源");
  await shot("point");
  await app.press("开启阴影");
  await app.press("聚光灯");
  await app.setColorScheme("dark");
  await shot("spot");
  await app.press("返回场景");
  await app.waitFor("场景控制");
});

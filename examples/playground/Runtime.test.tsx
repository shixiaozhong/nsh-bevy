import { open, test } from "nsh/test";

test("运行时引用、按帧旋转、原生补间和重新挂载", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const angle = () => app.texts().find(t => t.startsWith("转角"));
  const spin = async () => {
    await app.press("启动转子");
    await app.waitUntil(() => /  [1-9]/.test(angle() ?? ""), { timeout: 5000 });
  };
  await app.press("应用实验室");
  await app.press("运行时");
  await app.waitFor("转角  0°");
  await spin();
  await app.press("升起护罩");
  await app.wait(800);
  await app.press("暂停转子");
  const frozen = angle();
  await app.wait(300);
  if (angle() !== frozen) throw new Error("暂停后仍有帧回调");
  await app.window("main").screenshot(".nsh/runtime-raised.png");
  await app.press("降下护罩");
  await app.wait(800);
  await app.window("main").screenshot(".nsh/runtime-lowered.png");
  await app.press("复位装置");
  await app.waitFor("转角  0°");
  await app.setColorScheme("dark");
  await app.hover("启动转子");
  await app.wait(300);
  await app.window("main").screenshot(".nsh/runtime-dark.png");
  await spin();
  await app.press("数字孪生");
  await app.press("运行时");
  await app.waitFor("转角  0°");
  await spin();
});

test("批量更新、恢复最新属性与旧引用隔离", async () => {
  const app = await open("./fixtures/RuntimeRefs.tsx", { width: 800, height: 600 });
  await app.press("更新");
  await app.waitFor("1/0.5");
  await app.press("还原并卸载");
  await app.waitFor("x=2");
  await app.press("挂载");
  await app.press("检查");
  await app.waitFor("新对象旋转=0");
});

import { open, test } from "nsh/test";
test("画质", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("应用实验室");
  await app.press("画质");
  await app.waitFor("Dx12 · 2 对象");
  await shot("original");
  await app.press("ACES"); await shot("aces");
  await app.press("开启泛光"); await shot("bloom");
  await app.press("FXAA"); await shot("fxaa");
  await app.press("开启环境光遮蔽"); await shot("ssao");
  await app.waitFor("Dx12 · 2 对象");
  await app.press("MSAA 4×"); await app.press("关闭泛光"); await app.press("关闭");
  await app.waitFor("开启环境光遮蔽");
  await shot("restored");
});

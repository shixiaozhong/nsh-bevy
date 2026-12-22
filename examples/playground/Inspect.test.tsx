import { open, test } from "nsh/test";
test("装配检查", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("应用实验室");
  await app.press("装配检查");
  await app.waitFor("装配就绪");
  await shot("assembly");
  await app.press("剖切"); await shot("cut");
  await app.press("Y"); await app.press("后移"); await shot("offset");
  await app.waitFor("偏移   -0.20");
  await app.press("爆炸"); await shot("explode");
  await app.press("隔离"); await shot("isolate");
  await app.press("下一个零件"); await app.waitFor("当前零件   风扇罩");
  await app.press("透视"); await shot("xray");
  await app.press("下一个零件"); await app.press("装配");
  await app.waitFor("装配就绪");
});

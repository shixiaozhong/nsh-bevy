import { open, test } from "nsh/test";
test("场景调度", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("应用实验室");
  await app.press("场景调度");
  await app.waitUntil(()=>app.texts().includes("模型 1 · 实例 400"),{timeout:20000});
  await shot("near");
  await app.press("移出视野"); await app.waitFor("模型 0 · 实例 400"); await shot("outside");
  await app.press("移回视野"); await app.waitFor("模型 1 · 实例 400");
  await app.press("中景"); await app.waitFor("模型 0 · 实例 400"); await shot("mid");
  await app.press("远景"); await shot("far");
  await app.press("限制到 100 个实例"); await shot("limit");
  if(!app.texts().some(t=>t.includes("超出场景预算"))) throw new Error("预算未生效");
  await app.press("恢复预算"); await app.press("近景"); await app.waitFor("模型 1 · 实例 400");
  await shot("back");
});

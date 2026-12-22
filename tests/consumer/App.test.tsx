import { open, test } from "nsh/test";

test("local module imports, history, overlay and picking", async () => {
  const app=await open("./App.tsx",{width:800,height:600});
  await app.waitFor("Dx12 · 1");
  await app.waitFor("本地组件");
  await app.press("canvas");
  await app.waitFor("命中 cube");
  await app.window("main").screenshot(".nsh/installed.png");
});

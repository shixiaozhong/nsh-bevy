import { open, test } from "nsh/test";
test("变换编辑", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("应用实验室");
  await app.press("变换编辑");
  await shot("edit");
  await app.drag("axis-X",{x:65,y:0});
  await shot("drag");
  await app.waitFor("拖动完成");
  if (app.texts().includes("位置   0.00   0.00   0.00")) throw new Error("未移动");
  await app.press("旋转"); await app.press("Y 轴"); await app.press("增加");
  await app.waitFor("旋转   0.00   0.26   0.00");
  await app.press("缩放"); await app.press("Z 轴"); await app.press("减小");
  await app.waitFor("缩放   1.00   1.00   0.90");
  await app.press("关闭吸附"); await app.press("还原变换");
  await app.waitFor("位置   0.00   0.00   0.00");
});

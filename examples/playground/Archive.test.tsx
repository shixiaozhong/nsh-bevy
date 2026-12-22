import { open, test } from "nsh/test";
test("存档", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("应用实验室");
  await app.press("存档");
  await shot("start");
  await app.press("导入 JSON"); await app.waitUntil(()=>app.texts().some(t=>t.includes("操作失败")));
  await app.press("导出 JSON"); await app.waitFor("已导出 JSON");
  await app.press("沿 X 移动"); await app.waitFor("已移动 A"); await shot("moved");
  await app.press("撤销"); await app.waitFor("已撤销"); await shot("undo");
  await app.press("重做"); await app.waitFor("已重做"); await shot("redo");
  await app.press("保存到本机"); await app.waitFor("已保存到本机");
  await app.press("导入 JSON"); await app.waitFor("已导入 JSON"); await shot("imported");
  await app.press("读取存档"); await app.waitFor("已读取存档"); await shot("loaded");
  await app.press("撤销"); await app.press("沿 X 移动"); await app.press("重做");
  await app.waitFor("没有更新记录");
});

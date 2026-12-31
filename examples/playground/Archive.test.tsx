import { open, test } from "nsh/test";
test("scene archive", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("App Studio");
  await app.press("Archive");
  await app.waitFor("Click an object to select");
  await shot("start");
  await app.press("Import JSON"); await app.waitUntil(()=>app.texts().some(t=>t.includes("Operation failed")));
  await app.press("Export JSON"); await app.waitFor("Exported JSON");
  await app.press("Move Along X"); await app.waitFor("Moved A"); await shot("moved");
  await app.press("Undo"); await app.waitFor("Undone"); await shot("undo");
  await app.press("Redo"); await app.waitFor("Redone"); await shot("redo");
  await app.press("Save Locally"); await app.waitFor("Saved locally");
  await app.press("Import JSON"); await app.waitFor("Imported JSON"); await shot("imported");
  await app.press("Load Archive"); await app.waitFor("Loaded archive"); await shot("loaded");
  await app.press("Undo"); await app.press("Move Along X"); await app.press("Redo");
  await app.waitFor("No newer history");
});

import { open, test } from "nsh/test";
test("LOD and scene budget", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("App Studio");
  await app.press("LOD & Budget");
  await app.waitUntil(()=>app.texts().includes("Models 1 · Instances 400"),{timeout:20000});
  await shot("near");
  await app.press("Move Outside View"); await app.waitFor("Models 0 · Instances 400"); await shot("outside");
  await app.press("Move Into View"); await app.waitFor("Models 1 · Instances 400");
  await app.press("Mid"); await app.waitFor("Models 0 · Instances 400"); await shot("mid");
  await app.press("Far"); await shot("far");
  await app.press("Cap at 100 Instances"); await shot("limit");
  if(!app.texts().some(t=>t.includes("Scene budget exceeded"))) throw new Error("Budget was not enforced");
  await app.press("Restore Budget"); await app.press("Near"); await app.waitFor("Models 1 · Instances 400");
  await shot("back");
});

import { open, test } from "nsh/test";
test("assembly inspection", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  await app.press("App Studio");
  await app.press("Assembly Inspect");
  await app.waitFor("Assembly ready");
  await shot("assembly");
  await app.press("Section"); await shot("cut");
  await app.press("Y"); await app.press("Step Back"); await shot("offset");
  await app.waitFor("Offset   -0.20");
  await app.press("Explode"); await shot("explode");
  await app.press("Isolate"); await shot("isolate");
  await app.press("Next Part"); await app.waitFor("Current Part   Fan Shroud");
  await app.press("X-Ray"); await shot("xray");
  await app.press("Next Part"); await app.press("Assembly");
  await app.waitFor("Assembly ready");
});

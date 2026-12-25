import { open, test } from "nsh/test";

test("monitor projects controls and measures the pump", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const shot = async (name: string) => {
    await app.wait(550);
    await app.window("main").screenshot(".nsh/studio-" + name + ".png");
  };
  await app.press("App Studio");
  await app.waitFor("Pump connected");
  await shot("twin");
  console.log(app.texts().join("/"));
  await app.waitFor("Outlet Pressure");
  await app.press("Motor Alert");
  await app.waitFor("Focused on Drive Motor");
  await shot("focus");
  await app.press("Measure");
  await app.waitFor("5320.00 mm");
  await app.waitFor("90.0°");
  await app.setColorScheme("dark");
  await shot("measure");
  await app.press("Hidden");
  await shot("hidden");
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
});

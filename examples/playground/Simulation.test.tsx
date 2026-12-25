import { open, test } from "nsh/test";

test("rigid body collisions and reset, particles, 3D text picking, and scene inspection", async () => {
  const app = await open("./App.tsx", { width: 1080, height: 760 });
  const shot = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/sim-" + name + ".png");
  };
  await app.setColorScheme("light");
  await app.press("App Studio");
  await app.press("Simulation");
  await shot("init");
  await app.waitFor("Ball ready", { timeout: 15000 });
  await shot("ready");
  await app.press("Start Sim");
  await app.waitFor("Ball asleep", { timeout: 18000 });
  await shot("rest");
  await app.press("Start Particles");
  await app.waitFor("Sparks");
  await shot("sparks");
  await shot("moving");
  await app.press("Stop Particles");
  await shot("off");
  await app.press("Reset Ball");
  await app.waitFor("Ball ready");
  await shot("reset");
  await app.press("simulation", {position: {x: 396, y: 120}});
  await app.waitFor("Selected Title");
  await app.press("Focus Object");
  await shot("focus");
  await app.press("Reset View");
  await shot("wide");
});

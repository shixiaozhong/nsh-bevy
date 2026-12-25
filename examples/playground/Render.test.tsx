import { open, test } from "nsh/test";

test("Windows GLB lifecycle and equipment selection with three finishes", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const capture = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  const ready = (count: number) => app.waitUntil(
    () => app.texts().some((s) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu)\b/.test(s) && s.endsWith(" " + count + " entities")),
    { timeout: 15000 },
  );
  if (app.count("Pause Rotation")) await app.press("Pause Rotation");
  await ready(27);
  await app.press("Spaceship");
  await ready(3);
  await capture("glb");
  await app.press("Tilted");
  await capture("glb-tilt");
  await app.press("Scaled");
  await app.setColorScheme("dark");
  await capture("glb-small");
  await app.press("Orbit");
  await ready(25);
  await app.press("Spaceship");
  await ready(3);
  await app.press("Default");
  await capture("glb-reloaded");
  await app.press("Equipment");
  await ready(30);
  await capture("devices");
  await app.hover("canvas");
  await capture("devices-hover");
  await app.press("canvas");
  await capture("devices-selected");
  await app.waitFor("Selected P-02");
  await app.press("Metal");
  await capture("devices-metal");
  await app.press("Translucent");
  await capture("devices-alpha");
  await app.press("canvas", { position: { x: 15, y: 15 } });
  await app.waitFor("Click equipment to inspect selection");
});

test("nearest hit, world coordinates, propagation and invisible material", async () => {
  const app = await open("./fixtures/Picking.tsx", { width: 680, height: 460 });
  await app.waitUntil(() => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu)\/front$/.test(t)));
  await app.press("pick");
  await app.waitFor("front/front/1.5/4.5");
  await app.press("Hide Front");
  await app.waitUntil(() => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu)\/back$/.test(t)));
  await app.press("pick");
  await app.waitFor("back/group");
  await app.press("pick", { position: { x: 12, y: 12 } });
  await app.waitFor("miss");
});

test("device tree, node overrides and camera framing", async () => {
  const app = await open("./App.tsx", { width: 1140, height: 720 });
  const shot = async (name: string) => {
    await app.wait(450);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  await app.press("3D Device Viewer");
  await app.waitUntil(() => app.texts().includes("9 nodes"), { timeout: 15000 });
  await shot("pump");
  await app.hover("pump");
  await shot("pump-hover");
  await app.press("pump");
  await app.waitFor("Focus Part");
  await shot("pump-picked");
  await app.hover("Drive Motor");
  await app.press("Drive Motor");
  await app.waitFor("Motor");
  await shot("pump-motor");
  await app.press("Simulate Alert");
  await app.waitFor("Alert Active");
  await shot("pump-alarm");
  await app.press("Clear Alert");
  await app.press("Lift Part");
  await shot("pump-lift");
  await app.press("Lower Part");
  await app.press("Hide Part");
  await app.waitFor("Hidden");
  await shot("pump-hide");
  await app.press("Fan Shroud");
  await app.waitFor("Show parent node first");
  await app.press("Drive Motor");
  await app.press("Show Part");
  await app.press("Outlet Flange");
  await app.press("Focus Part");
  await app.setColorScheme("dark");
  await shot("pump-focus");
  await app.press("Reset All");
  await app.setViewport(820, 604);
  await app.press("Fit All");
  await shot("pump-small");
  await app.press("Terminal Box");
  await shot("pump-small-selected");
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
});

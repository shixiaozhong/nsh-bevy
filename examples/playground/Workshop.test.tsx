import { open, test } from "nsh/test";

test("mesh geometry, PBR, HDR and line controls", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/surface-" + name + ".png");
    console.log(name, app.texts().slice(0, 3).join(" / "));
  };
  const waitStatus = (detail: string, timeout?: number) => app.waitUntil(
    () => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu) · /.test(t) && t.endsWith(" · " + detail)),
    timeout ? { timeout } : undefined,
  );
  await app.press("Material Workshop");
  await waitStatus("4825 vertices · 2 objects", 25000);
  await shot("weave");
  await app.hover("Copper");
  await shot("hover");
  await app.press("Copper");
  await shot("copper");
  await app.press("Off");
  await shot("plain");
  await app.press("Skybox");
  await shot("sky");
  await app.press("Blue Glaze");
  await shot("blue");
  await app.press("Enable Glow");
  await shot("glow");
  await app.press("Hide Path");
  await waitStatus("4825 vertices · 1 objects");
  await shot("hidden");
  await app.press("Torus");
  await waitStatus("2425 vertices · 1 objects");
  await app.setColorScheme("dark");
  await shot("ring");
  await app.keyboard.press("Tab");
  await shot("keyboard");
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
});

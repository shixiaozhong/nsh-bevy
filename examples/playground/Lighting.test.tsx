import { open, test } from "nsh/test";

test("animated glTF with directional shadows, local lights and helpers", async () => {
  const app = await open("./App.tsx", { width: 1040, height: 680 });
  const shot = async (name: string) => {
    await app.wait(380);
    await app.window("main").screenshot(".nsh/" + name + ".png");
  };
  await app.press("Lighting & Animation");
  await app.waitUntil(() => app.texts().includes("Disassemble"), {timeout: 15000});
  await shot("studio");
  await app.press("Play Animation");
  await app.wait(1380);
  await app.press("Pause Animation");
  await shot("disassembled");
  await shot("paused");
  await app.press("Seek 1s");
  await shot("seek");
  await shot("seek-still");
  await app.press("First Frame");
  await shot("restarted");
  await app.press("Disable Shadows");
  await shot("unshadowed");
  await app.press("Hide Guides");
  await shot("plain");
  await app.press("Point");
  await shot("point");
  await app.press("Enable Shadows");
  await app.press("Spot");
  await app.setColorScheme("dark");
  await shot("spot");
  await app.press("Back to Scene");
  await app.waitFor("Scene Controls");
});

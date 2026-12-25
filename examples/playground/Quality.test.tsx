import { open, test } from "nsh/test";
test("render quality", async () => {
  const app = await open("./App.tsx", {width:1040,height:680});
  const shot = async (name: string) => {
    await app.wait(600);
    await app.window("main").screenshot(".nsh/studio-"+name+".png");
    console.log(name, app.texts().slice(6).join(" / "));
  };
  const rendered = () => app.waitUntil(
    () => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu) · 2 objects$/.test(t)),
  );
  await app.press("App Studio");
  await app.press("Quality");
  await rendered();
  await shot("original");
  await app.press("ACES"); await shot("aces");
  await app.press("Enable Bloom"); await shot("bloom");
  await app.press("FXAA"); await shot("fxaa");
  await app.press("Enable SSAO"); await shot("ssao");
  await rendered();
  await app.press("MSAA 4×"); await app.press("Disable Bloom"); await app.press("Off");
  await app.waitFor("Enable SSAO");
  await shot("restored");
});

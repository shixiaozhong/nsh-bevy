import { open, test } from "nsh/test";

test("local module imports, history, overlay and picking", async () => {
  const app=await open("./App.tsx",{width:800,height:600});
  await app.waitUntil(
    () => app.texts().some((t) => /^(Dx12|Metal|Vulkan|Gl|BrowserWebGpu) · 1$/.test(t)),
    { timeout: 15000 },
  );
  await app.waitFor("Local Module");
  await app.press("canvas");
  await app.waitFor("Hit cube");
  await app.window("main").screenshot(".nsh/installed.png");
});

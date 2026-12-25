import { open, test } from "nsh/test";

test("perspective and orthographic raycasts, pointer capture, and camera framing", async () => {
  const app = await open("./fixtures/Navigation.tsx", {width: 800, height: 600});
  const shot = async (name: string) => {
    await app.wait(650);
    await app.window("main").screenshot(".nsh/view-" + name + ".png");
  };
  await shot("perspective");
  await app.press("Query");
  await app.waitFor("perspective front/back");
  await app.press("Toggle Projection");
  await shot("ortho");
  await app.press("Query");
  await app.waitFor("ortho front/back");
  await app.press("viewport");
  await app.waitUntil(() => app.texts().some(t => t.includes("down parent") && t.includes("up") && t.includes("click")));
  await app.press("Clear");
  await app.rightClick("viewport");
  await app.waitFor("menu");
  // NSH 0.10.1 only injects wheel events on its non-GPU headless backend.
  await app.press("Clear");
  await app.drag("viewport", { x: 200, y: 0 });
  await app.waitFor("down parent start dragged up");
  await shot("drag");
  await app.press("Side View");
  await shot("side");
  await app.press("Focus");
  await shot("focus");
});

import { expect, open, test } from "nsh/test";

test("changing models, playback and reset", async () => {
  const app = await open("./App.tsx", { width: 1000, height: 634 });
  const initial = app.count("Pause Rotation") ? "Pause Rotation" : "Start Rotation";
  await app.press(initial);
  await app.waitFor(initial === "Pause Rotation" ? "Start Rotation" : "Pause Rotation");
  await app.press("Orbit");
  expect(app.count("text:Orbit")).toBe(2);
  await app.press("Sunset");
  await app.press("Fast");
  await app.press("Peaks");
  expect(app.count("text:Peaks")).toBe(2);
  await app.press("Spaceship");
  expect(app.count("text:Spaceship")).toBe(2);
  await app.press("Tilted");
  await app.press("Scaled");
  await app.press("Reset Scene");
  expect(app.count("text:Cube")).toBe(2);
  expect(app.count(initial)).toBe(1);
});

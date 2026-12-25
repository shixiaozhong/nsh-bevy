import { open, test } from "nsh/test";

test("preloading does not instantiate models and sparse updates preserve mesh, index, and picking", async () => {
  const app = await open("./fixtures/Resources.tsx", { width: 800, height: 600 });
  const shot = (name: string) => app.window("main").screenshot(".nsh/resources-" + name + ".png");
  await app.setColorScheme("light");
  await app.waitFor("Model and texture ready");
  await app.waitFor("Objects 3 · Models 1 · Instances 3 · Positions 7");
  await app.press("Query Position");
  await app.waitFor("Center hit instance 1");
  await shot("base");
  await app.press("Move Instance");
  await app.waitFor("Objects 3 · Models 1 · Instances 3 · Positions 1");
  await app.press("Query Position");
  await app.waitFor("Upper hit instance 1");
  await shot("moved");
  await app.press("Restore Instance");
  await app.waitFor("Objects 3 · Models 1 · Instances 3 · Positions 0");
  await app.press("Query Position");
  await app.waitFor("Center hit instance 1");
  await shot("restored");
  // Mounting a model and changing a map together may coalesce into a full snapshot.
  const waitForObjects = (count: number) => app.waitUntil(() =>
    app.texts().some(t => t.startsWith("Objects " + count + " · Models 1 · Instances 3 · ")));
  await app.press("Apply Assets");
  await waitForObjects(4);
  await shot("applied");
  await app.setColorScheme("dark");
  await app.wait(250);
  await shot("dark");
  await app.press("Hide Assets");
  await waitForObjects(3);
});

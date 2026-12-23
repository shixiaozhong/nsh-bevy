import { cleanup, signal, Text, View } from "nsh";
import { AngleMeasure, Camera3D, Canvas3D, createCameraController, DirectionalLight, DistanceMeasure,
  GLTFModel, Html3D, Label3D, Marker3D, ModelNode, OrbitControls } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { pump } from "./assets";

export function Twin() {
  const camera = createCameraController();
  const mode = signal(0), alarm = signal(false), t = signal(0), status = signal("载入泵组…");
  const timer = setInterval(() => t.update(k => k+1), 1000);
  cleanup(() => clearInterval(timer));
  const temp = () => (62.5 + 1.4*Math.sin(t()/4)).toFixed(1);
  const pressure = () => (0.46 + 0.02*Math.cos(t()/6)).toFixed(2);
  function focus() { alarm.set(true); camera.focus("pump","Motor"); }
  function reset() { alarm.set(false); camera.reset(); }
  return (
    <View class="flex-1 flex-row">
      <Canvas3D camera={camera} testID="twin" onFault={e => status.set(e)}>
        <Camera3D position={[-3,3.4,8.2]} />
        <DirectionalLight position={[-3,6,5]} illuminance={3900} />
        <OrbitControls />
        <GLTFModel id="pump" src={pump} onLoad={() => status.set("泵组已连接")} onClick={e => {
          if (e.nodeName === "Motor") focus();
        }}>
          <ModelNode name="Motor" highlighted={alarm()} />
        </GLTFModel>
        <If when={mode() === 0}>
          <Html3D position={[-1.3,1.55,0.25]} offset={[0,-36]} occlude distanceFactor={9}>
            <View class="w-32 bg-card rounded-lg p-3 border border-border gap-1">
              <Text class="font-semibold text-card-foreground">出口压力</Text>
              <Text class="text-sm text-muted-foreground">{pressure()+" MPa"}</Text>
            </View>
          </Html3D>
          <Marker3D id="alarm" position={[1.2,1.07,0.3]} radius={0.115} onClick={focus} />
          <Html3D position={[1.2,1.07,0.3]} offset={[0,-38]} interactive>
            <View class="bg-card rounded-lg w-36"><Action label="电机告警" onPress={focus} /></View>
          </Html3D>
          <Label3D position={[1.35,0.1,0.78]} occlude text={temp()+" °C"} />
        </If>
        <If when={mode() === 1}>
          <DistanceMeasure start={[-2.66,-1,1.25]} end={[2.66,-1,1.25]} unit="mm" />
          <AngleMeasure start={[-2.5,0,1]} vertex={[-1.34,0,1]} end={[-1.34,1.28,1]} />
        </If>
      </Canvas3D>
      <View class="w-64 p-5 gap-4 bg-card border-l border-border">
        <Text class="text-xl font-semibold text-card-foreground">数字孪生监控台</Text>
        <Text class="text-sm text-muted-foreground">P-01  /  模拟数据</Text>
        <Choices title="空间标注" options={["状态","测量","隐藏"]} value={mode()} change={i => {reset(); mode.set(i);}} />
        <Text class="text-card-foreground">{"温度   "+temp()+" °C"}</Text>
        <Text class="text-card-foreground">{"压力   "+pressure()+" MPa"}</Text>
        <Text class="text-card-foreground">{"转速   "+(1450+Math.round(7*Math.sin(t()/3)))+" rpm"}</Text>
        <Text class="text-sm text-destructive">{alarm() ? "已定位驱动电机" : "驱动电机振动偏高"}</Text>
        <Action label="定位电机" onPress={focus} primary />
        <Action label="复位视角" onPress={reset} />
        <Text class="text-sm text-muted-foreground">{status()}</Text>
      </View>
    </View>
  );
}

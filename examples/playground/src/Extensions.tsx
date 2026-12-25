import { Scroll, signal, Text, View } from "nsh";
import {
  Box, Camera3D, Canvas3D, DirectionalLight, Mesh, NativeComponent, PostProcess,
  RenderTexture, ShaderMaterial, Sphere, type MeshData,
} from "nsh-bevy";
import { Action, Choices } from "./ui";

const panel: MeshData = {
  positions: [[-1.1,-1.1,0], [1.1,-1.1,0], [1.1,1.1,0], [-1.1,1.1,0]],
  indices: [0,1,2,0,2,3], uvs: [[0,1],[1,1],[1,0],[0,0]],
};

export function Extensions() {
  const bands = signal(1), turned = signal(false), side = signal(false), screen = signal(true);
  const effect = signal(false), recover = signal(0), generation = signal(0), fault = signal("");
  const hit = signal("Click the left sphere or right screen");
  return <View class="flex-1 flex-row">
    <Canvas3D testID="extensions" recover={recover()} onFault={e => fault.set(e)}
      onRendererState={s => { if (s.state === "ready") generation.set(s.generation); }}>
      <Camera3D position={[0, 0.95, 7]} projection="orthographic" height={5.5} />
      <DirectionalLight position={[-3, 6, 4]} illuminance={4200} />
      <NativeComponent name="turntable" position={[-1.56, 0, 0]} params={{angle: turned() ? -0.72 : 0}}>
        <Sphere id="orb" radius={0.89} color="#328BAD" onClick={() => hit.set("Selected Sphere")}>
          <If when={bands() > 0}>
            <ShaderMaterial name="bands" uniforms={{color:"#1B5F89", accent:"#6CF1D1", frequency: bands() === 1 ? 3 : 8}} />
          </If>
        </Sphere>
        <Sphere position={[0.96,0.54,0.4]} radius={0.22} material={{color:"#FFAC52",unlit:true}} />
        <Box size={[1.95,0.18,1.2]} position={[0,-1.04,0]} color="#5E7DA3" />
      </NativeComponent>
      <Box size={[2.4,2.4,0.14]} position={[1.56,0,-0.1]} color="#8BAECE" />
      <Mesh id="screen" positions={panel.positions} indices={panel.indices} uvs={panel.uvs} position={[1.56,0,0]} color="#17293D" onClick={() => hit.set("Selected Screen")}>
        <If when={screen()}>
          <RenderTexture position={side() ? [0.6,1.55,2.8] : [-1.56,0.45,3.65]} target={[-1.56,0,0]}
            width={512} height={512} background="#233756" />
        </If>
      </Mesh>
      <If when={effect()}>
        <PostProcess name="duotone" uniforms={{ dark:"#21163A", light:"#FFB477", strength:1 }} />
      </If>
    </Canvas3D>
    <Scroll class="w-72 border-l border-border bg-card">
      <View class="p-4 gap-4">
        <Text class="text-xl font-semibold text-card-foreground">Shaders & Secondary Camera</Text>
        <Text class="text-sm text-muted-foreground">The right screen shows a live secondary camera feed.</Text>
        <Choices title="Sphere Material" options={["Standard","Wide Bands","Fine Bands"]} value={bands()} change={i => bands.set(i)} />
        <Action label={turned() ? "Reset Turntable" : "Turn Turntable"} onPress={() => turned.update(v => !v)} />
        <Action label={side() ? "Front Shot" : "Side Shot"} onPress={() => side.update(v => !v)} />
        <Action label={screen() ? "Hide Screen" : "Show Screen"} onPress={() => screen.update(v => !v)} />
        <Action primary label={effect() ? "Disable Duotone" : "Enable Duotone"} onPress={() => effect.update(v => !v)} />
        <Action label="Rebuild Canvas" onPress={() => recover.update(v => v + 1)} />
        <Text class="text-sm text-muted-foreground">{"Canvas Gen " + generation()}</Text>
        <Text class={fault() ? "text-destructive" : "text-card-foreground"}>{fault() || hit()}</Text>
      </View>
    </Scroll>
  </View>;
}

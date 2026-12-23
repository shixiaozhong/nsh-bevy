import { signal, Text, View } from "nsh";
import { AmbientLight, Box, Camera3D, Canvas3D, DirectionalLight, GLTFModel, Ground, OrbitControls, type CameraEffects } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { pump } from "./assets";

export function Quality() {
  const tone=signal(0), aa=signal(0), glow=signal(false), ao=signal(false), status=signal("载入中");
  const effects=():CameraEffects => ({
    toneMapping:(["none","reinhard","aces"] as const)[tone()],
    antiAlias:(["msaa4","fxaa","off"] as const)[aa()],
    bloom:glow()?0.32:0, ssao:ao(),
  });
  return <View class="flex-1 flex-row">
    <Canvas3D onFault={m=>status.set(m)} onRendered={f=>status.set(f.backend+" · "+f.count+" 对象")}>
      <Camera3D position={[-3.6,3.2,8]} effects={effects()} />
      <OrbitControls />
      <AmbientLight brightness={260} />
      <DirectionalLight position={[-3,5,3]} illuminance={3200} />
      <Ground size={12} y={-1.16} />
      <GLTFModel src={pump} />
      <Box position={[1.2,0.99,0]} size={[0.42,0.14,0.32]} material={{emissive:"#FF570A",emissiveIntensity:14}} />
    </Canvas3D>
    <View class="w-72 bg-card border-l border-border p-4 gap-4">
      <Text class="text-xl font-semibold text-card-foreground">渲染设置</Text>
      <Choices title="色调映射" options={["关闭","Reinhard","ACES"]} value={tone()} change={i=>tone.set(i)} />
      <Choices title="抗锯齿" options={["MSAA 4×","FXAA","无"]} value={aa()} change={i=>{aa.set(i);if(!i)ao.set(false);}} />
      <Action label={glow()?"关闭泛光":"开启泛光"} onPress={()=>glow.update(v=>!v)} />
      <Action label={ao()?"关闭环境光遮蔽":"开启环境光遮蔽"} onPress={()=>{if(!aa())aa.set(1);ao.update(v=>!v);}} />
      <Text class="text-sm text-muted-foreground">启用环境光遮蔽时，MSAA 会切换为 FXAA。</Text>
      <Text class="text-sm text-card-foreground">{status()}</Text>
    </View>
  </View>;
}

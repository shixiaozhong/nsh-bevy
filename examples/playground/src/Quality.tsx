import { signal, Text, View } from "nsh";
import { AmbientLight, Box, Camera3D, Canvas3D, DirectionalLight, GLTFModel, Ground, OrbitControls, type CameraEffects } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { pump } from "./assets";

export function Quality() {
  const tone=signal(0), aa=signal(0), glow=signal(false), ao=signal(false), status=signal("Loading");
  const effects=():CameraEffects => ({
    toneMapping:(["none","reinhard","aces"] as const)[tone()],
    antiAlias:(["msaa4","fxaa","off"] as const)[aa()],
    bloom:glow()?0.32:0, ssao:ao(),
  });
  const setTone=(i:number)=>{if(tone()!==i){tone.set(i);status.set("Updating");}};
  const setAa=(i:number)=>{if(aa()!==i){aa.set(i);if(!i)ao.set(false);status.set("Updating");}};
  const toggleGlow=()=>{glow.update(v=>!v);status.set("Updating");};
  const toggleAo=()=>{if(!aa())aa.set(1);ao.update(v=>!v);status.set("Updating");};
  return <View class="flex-1 flex-row">
    <Canvas3D onFault={m=>status.set(m)} onRendered={f=>status.set(f.backend+" · "+f.count+" objects")}>
      <Camera3D position={[-3.6,3.2,8]} effects={effects()} />
      <OrbitControls />
      <AmbientLight brightness={260} />
      <DirectionalLight position={[-3,5,3]} illuminance={3200} />
      <Ground size={12} y={-1.16} />
      <GLTFModel src={pump} />
      <Box position={[1.2,0.99,0]} size={[0.42,0.14,0.32]} material={{emissive:"#FF570A",emissiveIntensity:14}} />
    </Canvas3D>
    <View class="w-72 bg-card border-l border-border p-4 gap-4">
      <Text class="text-xl font-semibold text-card-foreground">Render Quality</Text>
      <Choices title="Tone Mapping" options={["Off","Reinhard","ACES"]} value={tone()} change={setTone} />
      <Choices title="Anti-Aliasing" options={["MSAA 4×","FXAA","None"]} value={aa()} change={setAa} />
      <Action label={glow()?"Disable Bloom":"Enable Bloom"} onPress={toggleGlow} />
      <Action label={ao()?"Disable SSAO":"Enable SSAO"} onPress={toggleAo} />
      <Text class="text-sm text-muted-foreground">Enabling SSAO switches MSAA to FXAA.</Text>
      <Text class="text-sm text-card-foreground">{status()}</Text>
    </View>
  </View>;
}

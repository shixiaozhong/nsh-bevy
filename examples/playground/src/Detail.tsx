import { signal, Text, View } from "nsh";
import { Box, Camera3D, Canvas3D, GLTFModel, Instances, LOD, OrbitControls, SceneBudget, type Vec3 } from "nsh-bevy";
import { Action, Choices } from "./ui";
import { pump } from "./assets";

const locations: Vec3[] = Array.from({length:400},(_,i)=>[(i%20-9.5)*0.7,-1.55,(Math.floor(i/20)-9.5)*0.7]);
export function Detail() {
  const step=signal(0), outside=signal(false), tight=signal(false), report=signal("正在统计…");
  const dist=[8,16,28];
  return <View class="flex-1 flex-row">
    <Canvas3D testID="detail" onFault={m=>report.set(m)} onStats={s=>{
      if(s.idle)report.set("模型 "+s.models+" · 实例 "+s.instances);
    }}>
      <Camera3D position={[0,3,dist[step()]]} />
      <OrbitControls />
      <SceneBudget models={1} instances={tight()?100:400} vertices={1000} />
      <Instances positions={locations} size={[0.62,0.1,0.62]} color="#35537E" />
      <LOD position={[outside()?100:0,0,0]} radius={3} distance={12} maxDistance={23}
        near={()=><GLTFModel src={pump} />}
        far={()=><Box size={[5,1.7,1.8]} color="#32BDBB" />} />
    </Canvas3D>
    <View class="w-72 p-4 gap-4 bg-card border-l border-border">
      <Text class="text-xl font-semibold text-card-foreground">按距离加载</Text>
      <Choices title="观察距离" options={["近景","中景","远景"]} value={step()} change={i=>step.set(i)} />
      <Text class="text-sm text-muted-foreground">近景加载泵组，中景使用简化外形。超出 23 米或离开视野后卸载。</Text>
      <Action label={outside()?"移回视野":"移出视野"} onPress={()=>outside.update(v=>!v)} />
      <Action label={tight()?"恢复预算":"限制到 100 个实例"} onPress={()=>tight.update(v=>!v)} />
      <Text class="text-card-foreground">{report()}</Text>
    </View>
  </View>;
}

import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Canvas3D, Label3D, SceneObjects, createSceneHistory, adjustTransform, type SceneDocument } from "nsh-bevy";

const sample: SceneDocument = {
  camera:[0,0,5], objects:[{id:"cube",kind:"box",color:"#3787EE",
    position:[0,0,0],rotation:[0,0,0],scale:[1,1,1]}],
};

function Example() {
  const status = signal("加载中");
  const history = createSceneHistory(sample, 2);
  const base = sample.objects[0];
  function validate() {
    const json=history.exportJSON();
    const moved={...base,...adjustTransform(base,"translate",0,0.48,0.25)};
    history.commit({...sample,objects:[moved]});
    if (!history.undo() || history.exportJSON()!==json) throw new Error("撤销后状态不匹配");
    if (!history.redo()) throw new Error("重做记录缺失");
    if (history.current().objects[0].position[0]!==0.5) throw new Error("重做后坐标不匹配");
    for (const objects of [[base,base],[{...base,scale:[1,0,1]}],[{...base,kind:"unknown"}],
      [{id:"asset",kind:"model",src:"../x.glb",position:[0,0,0],scale:[1,1,1],rotation:[0,0,0]}]]) {
      let rejected=false;
      try {history.importJSON(JSON.stringify({...sample,objects}));} catch {rejected=true;}
      if(!rejected || history.current().objects[0].position[0]!==0.5) throw new Error("非法导入改变了场景");
    }
    history.importJSON(json);
  }
  let checked=false;
  return <View class="flex-1 bg-background">
    <Canvas3D testID="canvas" onFault={e=>status.set(e)}
      onRendered={f=>{if (!checked) status.set(f.backend+" · "+f.count);}}>
      <SceneObjects document={history.current()} select={id=>{
        if(!checked) validate();
        checked=true;
        status.set("命中 "+id);
      }} />
      <Label3D position={[0,1,0]} text="本地组件" />
    </Canvas3D>
    <Text class="text-foreground">{status()}</Text>
  </View>;
}

mount(() => <Window id="main" title="本地接入验证" defaultSize={{width:800,height:600}}>{Example}</Window>);

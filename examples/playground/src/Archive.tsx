import { Scroll, signal, Storage, Text, View } from "nsh";
import { Canvas3D, createSceneHistory, OrbitControls, SceneObjects, type SceneDocument } from "nsh-bevy";
import { Action } from "./ui";
import { JsonField } from "./ui/JsonField";

const seed: SceneDocument = {
  camera:[3,2,6], objects:[
    {kind:"box",id:"A",position:[-0.85,0,0],rotation:[0,0.2,0],scale:[1.4,1.4,1.4],color:"#3484EC"},
    {kind:"sphere",id:"B",position:[0.85,0,0],rotation:[0,0,0],scale:[1.4,1.4,1.4],color:"#EB7546"},
  ],
};

export function Archive() {
  const history=createSceneHistory(seed), selected=signal("A"), text=signal("");
  const message=signal("点击物体选择"), key="nsh-bevy.studio.scene";
  const current=history.current;
  function move() {
    const doc=current();
    if(!doc.objects.some(o=>o.id===selected())) { message.set("请先选择对象");return; }
    history.commit({...doc,objects:doc.objects.map(o=>o.id!==selected()?o:
      {...o, position:[o.position[0]+0.5,o.position[1],o.position[2]]})});
    message.set("已移动 "+selected());
  }
  async function transfer(action:"load"|"save"|"import"|"export") {
    try {
      if (action==="save") { await Storage.setItem(key,history.exportJSON()); message.set("已保存到本机"); return; }
      if (action==="export") { text.set(history.exportJSON()); message.set("已导出 JSON"); return; }
      const json=action==="load"?await Storage.getItem(key):text();
      if (!json) throw new Error("没有场景数据");
      history.importJSON(json);
      selected.set(current().objects[0]?.id ?? "");
      message.set(action==="load"?"已读取存档":"已导入 JSON");
    } catch(e) {message.set("操作失败 "+String(e));}
  }
  return <View class="flex-1 flex-row">
    <Canvas3D testID="archive" onFault={e=>message.set(e)}>
      <OrbitControls />
      <SceneObjects document={current()} select={id=>selected.set(id)} />
    </Canvas3D>
    <View class="w-80 bg-card border-l border-border p-4 gap-3">
      <Text class="text-lg font-semibold text-card-foreground">{"场景存档   /   "+(selected()||"空")}</Text>
      <Text class="text-sm text-card-foreground">{message()}</Text>
      <Scroll class="flex-1"><View class="gap-3">
        <Action primary label="沿 X 移动" onPress={move} />
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="撤销" onPress={()=>message.set(history.undo()?"已撤销":"没有更早记录")} /></View>
          <View class="flex-1"><Action label="重做" onPress={()=>message.set(history.redo()?"已重做":"没有更新记录")} /></View>
        </View>
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="保存到本机" onPress={()=>transfer("save")} /></View>
          <View class="flex-1"><Action label="读取存档" onPress={()=>transfer("load")} /></View>
        </View>
        <JsonField value={text()} change={v=>text.set(v)} />
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="导出 JSON" onPress={()=>transfer("export")} /></View>
          <View class="flex-1"><Action label="导入 JSON" onPress={()=>transfer("import")} /></View>
        </View>
        <Text class="text-sm text-muted-foreground">保存会替换本机的示例存档。JSON 可复制到其他项目。</Text>
      </View></Scroll>
    </View>
  </View>;
}

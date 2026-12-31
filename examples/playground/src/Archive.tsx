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
  const message=signal("Loading"), key="nsh-bevy.studio.scene";
  const current=history.current;
  function move() {
    const doc=current();
    if(!doc.objects.some(o=>o.id===selected())) { message.set("Select an object first");return; }
    history.commit({...doc,objects:doc.objects.map(o=>o.id!==selected()?o:
      {...o, position:[o.position[0]+0.5,o.position[1],o.position[2]]})});
    message.set("Moved "+selected());
  }
  async function transfer(action:"load"|"save"|"import"|"export") {
    try {
      if (action==="save") { await Storage.setItem(key,history.exportJSON()); message.set("Saved locally"); return; }
      if (action==="export") { text.set(history.exportJSON()); message.set("Exported JSON"); return; }
      const json=action==="load"?await Storage.getItem(key):text();
      if (!json) throw new Error("No scene data");
      history.importJSON(json);
      selected.set(current().objects[0]?.id ?? "");
      message.set(action==="load"?"Loaded archive":"Imported JSON");
    } catch(e) {message.set("Operation failed "+String(e));}
  }
  return <View class="flex-1 flex-row">
    <Canvas3D testID="archive" onFault={e=>message.set(e)} onRendered={()=>{if(message()==="Loading")message.set("Click an object to select");}}>
      <OrbitControls />
      <SceneObjects document={current()} select={id=>selected.set(id)} />
    </Canvas3D>
    <View class="w-80 bg-card border-l border-border p-4 gap-3">
      <Text class="text-lg font-semibold text-card-foreground">{"Scene Archive   /   "+(selected()||"None")}</Text>
      <Text class="text-sm text-card-foreground">{message()}</Text>
      <Scroll class="flex-1"><View class="gap-3">
        <Action primary label="Move Along X" onPress={move} />
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="Undo" onPress={()=>message.set(history.undo()?"Undone":"No earlier history")} /></View>
          <View class="flex-1"><Action label="Redo" onPress={()=>message.set(history.redo()?"Redone":"No newer history")} /></View>
        </View>
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="Save Locally" onPress={()=>transfer("save")} /></View>
          <View class="flex-1"><Action label="Load Archive" onPress={()=>transfer("load")} /></View>
        </View>
        <JsonField value={text()} change={v=>text.set(v)} />
        <View class="flex-row gap-2">
          <View class="flex-1"><Action label="Export JSON" onPress={()=>transfer("export")} /></View>
          <View class="flex-1"><Action label="Import JSON" onPress={()=>transfer("import")} /></View>
        </View>
        <Text class="text-sm text-muted-foreground">Saving replaces the local sample archive. JSON can be copied into other apps.</Text>
      </View></Scroll>
    </View>
  </View>;
}

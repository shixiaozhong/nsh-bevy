import { Archive } from "./Archive";
import { Detail } from "./Detail";
import { Quality } from "./Quality";
import { Inspect } from "./Inspect";
import { Editor } from "./Editor";
import { signal, View } from "nsh";
import { Action, Choices } from "./ui";
import { Twin } from "./Twin";
import { RuntimeLab } from "./RuntimeLab";
import { Extensions } from "./Extensions";
import { Simulation } from "./Simulation";

export function Studio(props: { close: () => void }) {
  const tab = signal(0);
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center p-3 gap-4 bg-card border-b border-border">
        <View class="w-24"><Action label="Back to Scene" onPress={props.close} /></View>
        <View class="flex-1">
          <Choices title="App Studio" options={["Digital Twin","Transform Editor","Assembly Inspect","Quality","LOD & Budget","Archive","Runtime","Extensions","Simulation"]} value={tab()} change={i => tab.set(i)} />
        </View>
      </View>
      <If when={tab() === 0}><Twin /></If>
      <If when={tab() === 1}><Editor /></If>
      <If when={tab() === 2}><Inspect /></If>
      <If when={tab() === 3}><Quality /></If>
      <If when={tab() === 4}><Detail /></If>
      <If when={tab() === 5}><Archive /></If>
      <If when={tab() === 6}><RuntimeLab /></If>
      <If when={tab() === 7}><Extensions /></If>
      <If when={tab() === 8}><Simulation /></If>
    </View>
  );
}

import { Input } from "nsh/base";

export function JsonField(props:{ value:string; change:(v:string)=>void }) {
  return <Input multiline testID="json" class="bg-background text-foreground border border-border rounded-lg p-2 text-xs h-24 focus:border-ring"
    placeholder="Paste scene JSON" value={props.value} onChange={e=>props.change(e.value)} />;
}

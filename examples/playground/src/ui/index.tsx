import { Text, View } from "nsh";
import { Button, Toggle, ToggleGroup } from "nsh/base";

export function Action(props: { label: string; onPress: () => void; primary?: boolean }) {
  return (
    <Button
      class={props.primary
        ? "items-center justify-center rounded-lg bg-primary h-10 hover:opacity-85 active:opacity-70 border-2 border-primary focus-visible:border-ring"
        : "items-center justify-center rounded-lg bg-background h-10 hover:bg-muted active:opacity-70 border border-border focus-visible:border-ring"}
      onPress={props.onPress}
    >
      <Text class={props.primary ? "text-sm font-medium text-primary-foreground" : "text-sm text-foreground"}>
        {props.label}
      </Text>
    </Button>
  );
}

export function Choices(props: {
  title: string;
  options: readonly string[];
  value: number;
  change: (index: number) => void;
}) {
  return (
    <View class="gap-2">
      <Text class="text-sm font-medium text-foreground">{props.title}</Text>
      <ToggleGroup axis="horizontal" class="flex-row gap-1 p-1 rounded-lg bg-muted">
        <Each of={props.options}>{(option, index) => (
          <Toggle
            class="flex-1 items-center justify-center h-8 rounded-md border border-transparent aria-pressed:bg-background hover:opacity-80 active:opacity-60 focus-visible:border-ring"
            pressed={props.value === index()}
            onChange={() => props.change(index())}
          >
            <Text class={props.value === index() ? "text-sm text-foreground font-semibold" : "text-sm text-muted-foreground"}>
              {option()}
            </Text>
          </Toggle>
        )}</Each>
      </ToggleGroup>
    </View>
  );
}

export function NodeRow(props: {
  label: string; selected: boolean; indent: number; state: string; onPress: () => void;
}) {
  return (
    <Toggle pressed={props.selected} onChange={props.onPress}
      class="h-10 flex-row items-center px-2 rounded-md gap-2 border border-transparent hover:bg-muted active:opacity-70 aria-pressed:bg-accent focus-visible:border-ring">
      <View class={props.indent === 2 ? "w-6" : props.indent === 1 ? "w-2" : "w-0"} />
      <Text class={props.selected ? "flex-1 text-sm text-accent-foreground font-semibold" : "flex-1 text-sm text-foreground"}>
        {props.label}
      </Text>
      <Text class="text-xs text-muted-foreground">{props.state}</Text>
    </Toggle>
  );
}

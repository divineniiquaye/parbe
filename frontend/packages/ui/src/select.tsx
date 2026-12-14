"use client";

import { Select as BaseSelect } from "@base-ui/react/select";
import { Check, ChevronDown } from "lucide-react";
import { type ComponentProps, createContext, type ReactNode, useContext, useMemo } from "react";

import { cn } from "./cn";
import { POPUP_LAYER } from "./layers";
import { labelMap, type SelectLabels, summarizeValues, valueText } from "./select-labels";

interface SelectContextValue {
  multiple: boolean;
  labels: SelectLabels | undefined;
}

const SelectContext = createContext<SelectContextValue>({ multiple: false, labels: undefined });

export function Select<Value, Multiple extends boolean | undefined = false>(
  props: BaseSelect.Root.Props<Value, Multiple>,
) {
  const { items, multiple } = props;
  const labels = useMemo(() => labelMap(items), [items]);
  const context = useMemo(() => ({ multiple: multiple === true, labels }), [multiple, labels]);
  return (
    <SelectContext.Provider value={context}>
      <BaseSelect.Root<Value, Multiple> {...props} />
    </SelectContext.Provider>
  );
}

export type SelectSize = "md" | "sm";

const TRIGGER_SIZE: Record<SelectSize, string> = {
  md: "h-11 px-3 text-body",
  sm: "h-9 px-2.5 text-body-sm before:absolute before:-inset-1 before:content-['']",
};

export function SelectTrigger({
  size = "md",
  className,
  children,
  ...rest
}: ComponentProps<typeof BaseSelect.Trigger> & { size?: SelectSize }) {
  return (
    <BaseSelect.Trigger
      className={cn(
        "relative inline-flex w-full min-w-0 cursor-pointer items-center justify-between gap-2 rounded-btn-sm border-[1.5px] border-taupe bg-mist text-left font-sans text-ink transition-colors duration-fast ease-out-quart motion-reduce:transition-none aria-invalid:border-danger data-invalid:border-danger data-disabled:cursor-not-allowed data-disabled:opacity-50",
        TRIGGER_SIZE[size],
        className,
      )}
      {...rest}
    >
      {children}
      <BaseSelect.Icon className="flex shrink-0 text-taupe">
        <ChevronDown aria-hidden="true" size={18} strokeWidth={1.5} />
      </BaseSelect.Icon>
    </BaseSelect.Trigger>
  );
}

export function SelectValue({
  placeholder,
  className,
}: {
  placeholder?: ReactNode;
  className?: string;
}) {
  const { multiple, labels } = useContext(SelectContext);
  const empty = <span className="text-slate">{placeholder}</span>;
  // With `items`, the trigger names the choice even before the list has mounted. Without them, Base UI
  // resolves the label from the mounted items, as before.
  let children: ((value: unknown) => ReactNode) | undefined;
  if (multiple) {
    children = (values: unknown) => {
      const text = summarizeValues(Array.isArray(values) ? values : [], labels);
      return text ?? empty;
    };
  } else if (labels) {
    children = (value: unknown) =>
      value === null || value === undefined ? empty : valueText(value, labels);
  }
  return (
    <BaseSelect.Value
      className={cn("min-w-0 truncate", className)}
      placeholder={placeholder === undefined ? undefined : empty}
    >
      {children}
    </BaseSelect.Value>
  );
}

export function SelectContent({
  children,
  className,
  ...rest
}: { children: ReactNode; className?: string } & Omit<
  ComponentProps<typeof BaseSelect.Positioner>,
  "children" | "className"
>) {
  return (
    <BaseSelect.Portal>
      <BaseSelect.Positioner className={POPUP_LAYER} sideOffset={6} {...rest}>
        <BaseSelect.Popup
          className={cn(
            "max-h-[min(24rem,var(--available-height))] w-[var(--anchor-width)] min-w-48 overflow-y-auto rounded-card-sm border border-mortar bg-paper p-2 text-ink outline-none",
            className,
          )}
        >
          {children}
        </BaseSelect.Popup>
      </BaseSelect.Positioner>
    </BaseSelect.Portal>
  );
}

export function SelectItem({
  className,
  children,
  wrap = false,
  ...rest
}: ComponentProps<typeof BaseSelect.Item> & { wrap?: boolean }) {
  const { multiple } = useContext(SelectContext);
  return (
    <BaseSelect.Item
      className={cn(
        "group flex min-h-11 min-w-0 cursor-pointer select-none items-center gap-3 rounded-btn-sm px-3 font-sans text-body text-ink data-highlighted:bg-mist data-disabled:cursor-not-allowed data-disabled:opacity-50",
        className,
      )}
      {...rest}
    >
      {multiple ? (
        <span
          aria-hidden="true"
          className="grid size-5 shrink-0 place-items-center rounded-btn-sm border-[1.5px] border-taupe text-paper group-data-selected:border-ink group-data-selected:bg-ink"
        >
          <Check size={14} strokeWidth={2.5} className="invisible group-data-selected:visible" />
        </span>
      ) : null}
      <BaseSelect.ItemText className={cn("min-w-0 flex-1", wrap ? "break-words" : "truncate")}>
        {children}
      </BaseSelect.ItemText>
      {multiple ? null : (
        <BaseSelect.ItemIndicator className="flex shrink-0">
          <Check aria-hidden="true" size={16} strokeWidth={2} />
        </BaseSelect.ItemIndicator>
      )}
    </BaseSelect.Item>
  );
}

export const SelectGroup = BaseSelect.Group;

export function SelectGroupLabel({
  className,
  ...rest
}: ComponentProps<typeof BaseSelect.GroupLabel>) {
  return (
    <BaseSelect.GroupLabel
      className={cn("px-3 pt-3 pb-1 font-mono text-caption uppercase text-slate", className)}
      {...rest}
    />
  );
}

export function SelectSeparator({
  className,
  ...rest
}: ComponentProps<typeof BaseSelect.Separator>) {
  return <BaseSelect.Separator className={cn("my-2 h-px bg-mortar", className)} {...rest} />;
}

import { Combobox as BaseCombobox } from "@base-ui/react/combobox";
import { Check, ChevronDown } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "./cn";
import { POPUP_LAYER } from "./layers";

export const Combobox = BaseCombobox.Root;

export function ComboboxInput({ className, ...rest }: ComponentProps<typeof BaseCombobox.Input>) {
  return (
    <BaseCombobox.InputGroup className="relative flex h-11 w-full min-w-0 items-center rounded-btn-sm border-[1.5px] border-taupe bg-mist focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-clay aria-invalid:border-danger data-disabled:cursor-not-allowed data-disabled:opacity-50">
      <BaseCombobox.Input
        className={cn(
          "h-full min-w-0 flex-1 bg-transparent px-3 font-sans text-body text-ink placeholder:text-slate outline-none disabled:cursor-not-allowed",
          className,
        )}
        {...rest}
      />
      <BaseCombobox.Trigger
        aria-label="Show options"
        className="inline-flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-btn-sm text-taupe hover:text-ink"
      >
        <ChevronDown aria-hidden="true" size={18} strokeWidth={1.5} />
      </BaseCombobox.Trigger>
    </BaseCombobox.InputGroup>
  );
}

export function ComboboxContent({
  children,
  emptyText = "No matches",
  className,
}: {
  children: ComponentProps<typeof BaseCombobox.List>["children"];
  emptyText?: ReactNode;
  className?: string;
}) {
  return (
    <BaseCombobox.Portal>
      <BaseCombobox.Positioner className={POPUP_LAYER} sideOffset={6}>
        <BaseCombobox.Popup
          className={cn(
            "w-[var(--anchor-width)] min-w-48 overflow-hidden rounded-card-sm border border-mortar bg-paper p-2 text-ink outline-none",
            className,
          )}
        >
          <BaseCombobox.Empty className="px-3 py-3 font-sans text-body-sm text-slate">
            {emptyText}
          </BaseCombobox.Empty>
          <BaseCombobox.List className="max-h-[min(20rem,var(--available-height))] overflow-y-auto outline-none">
            {children}
          </BaseCombobox.List>
        </BaseCombobox.Popup>
      </BaseCombobox.Positioner>
    </BaseCombobox.Portal>
  );
}

export function ComboboxItem({
  className,
  children,
  ...rest
}: ComponentProps<typeof BaseCombobox.Item>) {
  return (
    <BaseCombobox.Item
      className={cn(
        "flex min-h-11 cursor-pointer select-none items-center gap-3 rounded-btn-sm px-3 font-sans text-body text-ink data-highlighted:bg-mist data-disabled:cursor-not-allowed data-disabled:opacity-50",
        className,
      )}
      {...rest}
    >
      <span className="min-w-0 flex-1 truncate">{children}</span>
      <BaseCombobox.ItemIndicator className="flex shrink-0">
        <Check aria-hidden="true" size={16} strokeWidth={2} />
      </BaseCombobox.ItemIndicator>
    </BaseCombobox.Item>
  );
}

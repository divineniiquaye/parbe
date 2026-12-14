import { Popover as BasePopover } from "@base-ui/react/popover";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "./cn";
import { POPUP_LAYER } from "./layers";

export const Popover = BasePopover.Root;
export const PopoverTrigger = BasePopover.Trigger;
export const PopoverClose = BasePopover.Close;

export function PopoverContent({
  children,
  className,
  initialFocus,
  ...rest
}: {
  children: ReactNode;
  className?: string;
  initialFocus?: ComponentProps<typeof BasePopover.Popup>["initialFocus"];
} & Omit<ComponentProps<typeof BasePopover.Positioner>, "children" | "className">) {
  return (
    <BasePopover.Portal>
      <BasePopover.Positioner className={POPUP_LAYER} sideOffset={8} {...rest}>
        <BasePopover.Popup
          initialFocus={initialFocus}
          className={cn(
            "w-[min(20rem,calc(100vw-2rem))] rounded-card-sm border border-mortar bg-paper p-5 text-ink outline-none transition-[opacity,transform] duration-fast ease-out-quart data-ending-style:opacity-0 data-starting-style:opacity-0 motion-reduce:transition-none",
            className,
          )}
        >
          {children}
        </BasePopover.Popup>
      </BasePopover.Positioner>
    </BasePopover.Portal>
  );
}

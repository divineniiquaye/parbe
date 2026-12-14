import { Menu as BaseMenu } from "@base-ui/react/menu";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "./cn";
import { POPUP_LAYER } from "./layers";

export const Menu = BaseMenu.Root;
export const MenuTrigger = BaseMenu.Trigger;

export function MenuContent({
  children,
  className,
  ...rest
}: { children: ReactNode; className?: string } & Omit<
  ComponentProps<typeof BaseMenu.Positioner>,
  "children" | "className"
>) {
  return (
    <BaseMenu.Portal>
      <BaseMenu.Positioner className={POPUP_LAYER} sideOffset={6} {...rest}>
        <BaseMenu.Popup
          className={cn(
            "min-w-52 rounded-card-sm border border-mortar bg-paper p-2 text-ink outline-none transition-[opacity] duration-fast ease-out-quart data-ending-style:opacity-0 data-starting-style:opacity-0 motion-reduce:transition-none",
            className,
          )}
        >
          {children}
        </BaseMenu.Popup>
      </BaseMenu.Positioner>
    </BaseMenu.Portal>
  );
}

export function MenuItem({ className, ...rest }: ComponentProps<typeof BaseMenu.Item>) {
  return (
    <BaseMenu.Item
      className={cn(
        "flex min-h-11 cursor-pointer select-none items-center rounded-btn-sm px-3 font-sans text-body-sm text-ink outline-none data-highlighted:bg-mist data-disabled:opacity-50",
        className,
      )}
      {...rest}
    />
  );
}

export function MenuSeparator({ className, ...rest }: ComponentProps<typeof BaseMenu.Separator>) {
  return <BaseMenu.Separator className={cn("my-2 h-px bg-mortar", className)} {...rest} />;
}

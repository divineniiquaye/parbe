import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import type { ComponentProps } from "react";

import { cn } from "./cn";

export const Tabs = BaseTabs.Root;

export function TabsList({ className, ...rest }: ComponentProps<typeof BaseTabs.List>) {
  return (
    <BaseTabs.List
      className={cn(
        "inline-flex max-w-full flex-nowrap gap-1 overflow-x-auto overscroll-x-contain rounded-pill bg-mist p-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
        className,
      )}
      {...rest}
    />
  );
}

export function TabsTab({ className, ...rest }: ComponentProps<typeof BaseTabs.Tab>) {
  return (
    <BaseTabs.Tab
      className={cn(
        "inline-flex min-h-11 shrink-0 cursor-pointer items-center whitespace-nowrap rounded-pill px-4 font-sans text-body-sm font-medium text-slate transition-colors duration-fast ease-out-quart hover:text-ink data-active:bg-ink data-active:text-paper data-disabled:opacity-50 motion-reduce:transition-none",
        className,
      )}
      {...rest}
    />
  );
}

export function TabsPanel({ className, ...rest }: ComponentProps<typeof BaseTabs.Panel>) {
  return <BaseTabs.Panel className={cn("outline-none", className)} {...rest} />;
}

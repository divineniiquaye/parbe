"use client";

import {
  type ButtonHTMLAttributes,
  type ReactNode,
  useCallback,
  useRef,
  useSyncExternalStore,
} from "react";

import { Popover, PopoverContent, PopoverTrigger } from "./popover";
import { Sheet, SheetContent, SheetTitle, SheetTrigger } from "./sheet";

const WIDE_QUERY = "(min-width: 768px)";

export function useIsWide(): boolean {
  return useSyncExternalStore(
    (notify) => {
      const media = window.matchMedia(WIDE_QUERY);
      media.addEventListener("change", notify);
      return () => media.removeEventListener("change", notify);
    },
    () => window.matchMedia(WIDE_QUERY).matches,
    // Server render and first hydration pass use the narrow layout; the trigger markup is identical.
    () => false,
  );
}

interface DateOverlayProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  trigger: ReactNode;
  triggerProps: ButtonHTMLAttributes<HTMLButtonElement>;
  children: ReactNode;
}

export function DateOverlay({
  open,
  onOpenChange,
  title,
  trigger,
  triggerProps,
  children,
}: DateOverlayProps) {
  const isWide = useIsWide();
  const panelRef = useRef<HTMLDivElement>(null);
  const initialFocus = useCallback(
    () => panelRef.current?.querySelector<HTMLElement>('button[tabindex="0"]') ?? true,
    [],
  );

  if (isWide) {
    return (
      <Popover open={open} onOpenChange={onOpenChange}>
        <PopoverTrigger {...triggerProps}>{trigger}</PopoverTrigger>
        <PopoverContent
          align="start"
          side="bottom"
          collisionPadding={12}
          initialFocus={initialFocus}
          className="w-auto p-4"
        >
          <div ref={panelRef}>{children}</div>
        </PopoverContent>
      </Popover>
    );
  }

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetTrigger {...triggerProps}>{trigger}</SheetTrigger>
      <SheetContent
        side="bottom"
        initialFocus={initialFocus}
        className="max-h-[92dvh] p-3 pt-4 pb-[max(0.75rem,env(safe-area-inset-bottom))]"
      >
        <SheetTitle className="pr-12 font-sans text-subheading font-medium text-ink">
          {title}
        </SheetTitle>
        <div ref={panelRef} className="mt-4 flex justify-center">
          {children}
        </div>
      </SheetContent>
    </Sheet>
  );
}

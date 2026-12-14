"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useCallback } from "react";

import { Sheet, SheetContent, SheetTitle } from "@superhost/ui";

export function LogSheet({ closeHref, children }: { closeHref: string; children: ReactNode }) {
  const router = useRouter();
  const onOpenChange = useCallback(
    (open: boolean) => {
      if (!open) router.push(closeHref, { scroll: false });
    },
    [closeHref, router],
  );
  return (
    <Sheet open onOpenChange={onOpenChange}>
      <SheetContent side="right" className="max-sm:inset-0 max-sm:w-full max-sm:rounded-none">
        <SheetTitle className="m-0 pr-12 pt-5 pl-6 font-sans text-subheading-lg font-semibold text-ink">
          Message details
        </SheetTitle>
        {children}
      </SheetContent>
    </Sheet>
  );
}

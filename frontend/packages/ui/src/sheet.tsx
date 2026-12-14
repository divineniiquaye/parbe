import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { X } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "./cn";

export const Sheet = BaseDialog.Root;
export const SheetTrigger = BaseDialog.Trigger;
export const SheetClose = BaseDialog.Close;
export const SheetTitle = BaseDialog.Title;
export const SheetDescription = BaseDialog.Description;

export type SheetSide = "right" | "bottom";

const POSITION: Record<SheetSide, string> = {
  right:
    "inset-y-3 right-3 w-[min(28rem,calc(100vw-1.5rem))] rounded-card data-starting-style:translate-x-8 data-ending-style:translate-x-8",
  bottom:
    "inset-x-3 bottom-3 max-h-[85vh] w-auto rounded-card data-starting-style:translate-y-8 data-ending-style:translate-y-8",
};

export function SheetContent({
  side = "right",
  children,
  className,
  ...rest
}: { side?: SheetSide; children: ReactNode; className?: string } & Omit<
  ComponentProps<typeof BaseDialog.Popup>,
  "children" | "className"
>) {
  return (
    <BaseDialog.Portal>
      <BaseDialog.Backdrop className="fixed inset-0 z-50 bg-ink/40 transition-opacity duration-base ease-out-quart data-ending-style:opacity-0 data-starting-style:opacity-0 motion-reduce:transition-none" />
      <BaseDialog.Popup
        className={cn(
          "fixed z-50 overflow-y-auto bg-paper text-ink outline-none transition-[opacity,transform] duration-base ease-out-quart data-ending-style:opacity-0 data-starting-style:opacity-0 motion-reduce:transition-none motion-reduce:transform-none",
          POSITION[side],
          className,
        )}
        {...rest}
      >
        {children}
        <BaseDialog.Close
          aria-label="Close"
          className="absolute top-3 right-3 inline-flex size-11 cursor-pointer items-center justify-center rounded-btn-sm text-ink hover:bg-mist"
        >
          <X aria-hidden="true" size={20} strokeWidth={1.5} />
        </BaseDialog.Close>
      </BaseDialog.Popup>
    </BaseDialog.Portal>
  );
}

import { Checkbox as BaseCheckbox } from "@base-ui/react/checkbox";
import { Check } from "lucide-react";
import type { ComponentProps } from "react";

import { cn } from "./cn";

export function Checkbox({ className, ...rest }: ComponentProps<typeof BaseCheckbox.Root>) {
  return (
    <BaseCheckbox.Root
      className={cn(
        "relative inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-[4px] border-[1.5px] border-ink bg-paper text-paper data-checked:bg-ink data-disabled:cursor-not-allowed data-disabled:opacity-50 before:absolute before:-inset-2.5 before:content-['']",
        className,
      )}
      {...rest}
    >
      <BaseCheckbox.Indicator className="flex">
        <Check aria-hidden="true" size={16} strokeWidth={2} />
      </BaseCheckbox.Indicator>
    </BaseCheckbox.Root>
  );
}

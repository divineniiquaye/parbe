import { Switch as BaseSwitch } from "@base-ui/react/switch";
import type { ComponentProps } from "react";

import { cn } from "./cn";

export function Switch({ className, ...rest }: ComponentProps<typeof BaseSwitch.Root>) {
  return (
    <BaseSwitch.Root
      className={cn(
        "relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full bg-taupe p-0.5 transition-colors duration-fast ease-out-quart data-checked:bg-ink data-disabled:cursor-not-allowed data-disabled:opacity-50 motion-reduce:transition-none before:absolute before:-inset-x-0 before:-inset-y-2.5 before:content-['']",
        className,
      )}
      {...rest}
    >
      <BaseSwitch.Thumb className="block size-5 rounded-full bg-paper transition-transform duration-fast ease-out-quart data-checked:translate-x-5 motion-reduce:transition-none" />
    </BaseSwitch.Root>
  );
}

import type { HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

export interface TagProps extends HTMLAttributes<HTMLSpanElement> {
  ref?: Ref<HTMLSpanElement>;
}

export function Tag({ className, ref, ...rest }: TagProps) {
  return (
    <span
      ref={ref}
      className={cn(
        "inline-flex items-center rounded-tag bg-sandy px-3 py-1 font-mono text-caption uppercase text-ink",
        className,
      )}
      {...rest}
    />
  );
}

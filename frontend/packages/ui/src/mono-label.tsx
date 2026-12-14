import type { HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

export type MonoLabelTone = "default" | "inverse";

export interface MonoLabelProps extends HTMLAttributes<HTMLSpanElement> {
  tone?: MonoLabelTone;
  ref?: Ref<HTMLSpanElement>;
}

export function MonoLabel({ tone = "default", className, ref, ...rest }: MonoLabelProps) {
  return (
    <span
      ref={ref}
      className={cn(
        "font-mono text-caption uppercase",
        tone === "inverse" ? "text-mortar" : "text-slate",
        className,
      )}
      {...rest}
    />
  );
}

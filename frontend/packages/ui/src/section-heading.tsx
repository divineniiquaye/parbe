import type { HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

export interface SectionHeadingProps extends HTMLAttributes<HTMLHeadingElement> {
  as?: "h2" | "h3" | "h4";
  ref?: Ref<HTMLHeadingElement>;
}

export function SectionHeading({ as: Tag = "h2", className, ref, ...rest }: SectionHeadingProps) {
  return (
    <Tag
      ref={ref}
      className={cn(
        "m-0 font-sans font-book uppercase leading-[1.1] tracking-[-0.02em] text-ink text-heading-sm md:text-heading",
        className,
      )}
      {...rest}
    />
  );
}

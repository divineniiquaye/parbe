import type { HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

export type DisplaySize = "xl" | "lg" | "md";

const SIZE: Record<DisplaySize, string> = {
  xl: "text-[clamp(56px,11vw,130px)] leading-[0.9] tracking-[-0.03em]",
  lg: "text-[clamp(48px,7vw,80px)] leading-[0.9] tracking-[-0.03em]",
  md: "text-heading-lg",
};

export interface DisplayHeadingProps extends HTMLAttributes<HTMLHeadingElement> {
  as?: "h1" | "h2" | "h3";
  size?: DisplaySize;
  ref?: Ref<HTMLHeadingElement>;
}

export function DisplayHeading({
  as: Tag = "h1",
  size = "xl",
  className,
  ref,
  ...rest
}: DisplayHeadingProps) {
  return (
    <Tag
      ref={ref}
      className={cn("m-0 font-display font-normal uppercase text-ink", SIZE[size], className)}
      {...rest}
    />
  );
}

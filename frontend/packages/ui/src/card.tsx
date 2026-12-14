import type { ElementType, HTMLAttributes, Ref } from "react";

import { cn } from "./cn";

export type CardTone = "paper" | "ink" | "mist" | "sand";
export type CardSize = "sm" | "md" | "lg";

const TONE: Record<CardTone, string> = {
  paper: "bg-paper text-ink",
  ink: "bg-ink text-paper",
  mist: "bg-mist text-ink",
  sand: "bg-sand text-ink",
};

const PADDING: Record<CardSize, string> = {
  sm: "p-5",
  md: "p-6",
  lg: "p-10",
};

const RADIUS: Record<CardSize, string> = {
  sm: "rounded-card-sm",
  md: "rounded-card",
  lg: "rounded-card-lg",
};

const ARC_RADIUS = "rounded-t-card-lg rounded-b-none";

export interface CardProps extends HTMLAttributes<HTMLElement> {
  tone?: CardTone;
  size?: CardSize;
  arc?: boolean;
  as?: ElementType;
  ref?: Ref<HTMLElement>;
}

export function Card({
  tone = "paper",
  size = "md",
  arc = false,
  as,
  className,
  ref,
  ...rest
}: CardProps) {
  const Comp: ElementType = as ?? "div";
  return (
    <Comp
      ref={ref}
      data-tone={tone === "ink" ? "ink" : undefined}
      className={cn(TONE[tone], PADDING[size], arc ? ARC_RADIUS : RADIUS[size], className)}
      {...rest}
    />
  );
}

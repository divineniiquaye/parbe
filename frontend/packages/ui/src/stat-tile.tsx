import type { ReactNode } from "react";

import { Card } from "./card";
import { cn } from "./cn";

export type StatTileSize = "md" | "sm";

export interface StatTileProps {
  label: string;
  value: ReactNode;
  sub?: ReactNode;
  mono?: boolean;
  size?: StatTileSize;
  className?: string;
}

const VALUE_SIZE: Record<StatTileSize, string> = {
  md: "text-[32px] leading-[1.15]",
  sm: "text-[24px] leading-[1.2]",
};

export function StatTile({
  label,
  value,
  sub,
  mono = false,
  size = "md",
  className,
}: StatTileProps) {
  return (
    <Card size="sm" className={cn("flex min-w-0 flex-col gap-2", className)}>
      <p className="m-0 font-mono text-caption uppercase text-slate">{label}</p>
      <p
        className={cn(
          "m-0 break-words text-ink",
          VALUE_SIZE[size],
          mono ? "font-mono font-normal" : "font-sans font-semibold",
        )}
      >
        {value}
      </p>
      {sub ? <p className="m-0 font-sans text-body-sm text-slate">{sub}</p> : null}
    </Card>
  );
}

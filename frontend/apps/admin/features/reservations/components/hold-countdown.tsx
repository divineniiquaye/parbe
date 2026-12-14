import { cn } from "@superhost/ui";

import { holdCountdown } from "../hold";

export function HoldCountdown({
  holdExpiresAt,
  className,
}: {
  holdExpiresAt: string | null;
  className?: string;
}) {
  const label = holdCountdown(holdExpiresAt);
  if (!label) {
    return <span className={cn("font-mono text-caption text-slate", className)}>—</span>;
  }
  return (
    <span
      className={cn(
        "whitespace-nowrap font-mono text-caption uppercase",
        label === "Hold expired" ? "text-danger" : "text-slate",
        className,
      )}
    >
      {label}
    </span>
  );
}

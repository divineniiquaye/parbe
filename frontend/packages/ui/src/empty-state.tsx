import type { ReactNode } from "react";

import { Card } from "./card";
import { cn } from "./cn";
import { MonoLabel } from "./mono-label";

export interface EmptyStateProps {
  label: string;
  children: ReactNode;
  action?: ReactNode;
  className?: string;
}

export function EmptyState({ label, children, action, className }: EmptyStateProps) {
  return (
    <Card tone="mist" size="sm" className={cn("flex flex-col items-start gap-3", className)}>
      <MonoLabel>{label}</MonoLabel>
      <p className="m-0 font-sans text-body text-slate">{children}</p>
      {action ? <div className="mt-2">{action}</div> : null}
    </Card>
  );
}

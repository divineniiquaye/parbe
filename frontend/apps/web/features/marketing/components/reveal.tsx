import type { ReactNode } from "react";

import { cn } from "@superhost/ui";

export function Reveal({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div data-reveal className={cn(className)}>
      {children}
    </div>
  );
}

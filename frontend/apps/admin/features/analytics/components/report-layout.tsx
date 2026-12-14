import type { ReactNode } from "react";

import { Card, cn, EmptyState, SectionHeading } from "@superhost/ui";

import { REPORT_BLOCK } from "../layout";

/*
 * The blocks every analytics tab shares (design-tokens.md §8.8). Empty is always the same sentence,
 * and an error is a sentence in place of the tab, never an error page (api.md §28).
 */

export const CARD_HEADING = "text-subheading-lg md:text-subheading-lg";

export function ReportError({ message }: { message: string }) {
  return <EmptyState label="Could not load">{message}</EmptyState>;
}

export function ReportEmpty() {
  return <EmptyState label="No data">No data for these dates.</EmptyState>;
}

export function ReportSection({
  title,
  children,
  className,
}: {
  title: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={cn(REPORT_BLOCK, className)}>
      <SectionHeading as="h2" className={CARD_HEADING}>
        {title}
      </SectionHeading>
      {children}
    </section>
  );
}

export function ChartCard({
  title,
  children,
  className,
}: {
  title: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <Card size="sm" className={cn("flex min-w-0 flex-col gap-4", className)}>
      <SectionHeading as="h2" className={CARD_HEADING}>
        {title}
      </SectionHeading>
      {children}
    </Card>
  );
}

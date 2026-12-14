/*
 * The analytics tables (design-tokens.md §8.8, AN-03). Each report is one paper surface with compact
 * divided rows. Dense reports switch to labelled rows on phones; ordinary reports keep their header.
 *
 * The table keeps its native layout at every breakpoint. Explicit roles and the named scroll region
 * keep the report semantics clear and make wide tables reachable from the keyboard.
 */
/* oxlint-disable jsx-a11y/no-redundant-roles, jsx-a11y/no-interactive-element-to-noninteractive-role, jsx-a11y/no-noninteractive-tabindex */
import type { ReactNode } from "react";

import { cn } from "@superhost/ui";

import {
  LONG_TEXT,
  REPORT_CAPTION,
  REPORT_CELL,
  REPORT_HEADER_CELL,
  REPORT_REGION,
  REPORT_ROW,
  REPORT_TABLE,
  REPORT_TABLE_STACKED,
} from "../layout";

export function ReportTable({
  label,
  children,
  mobileLayout = "table",
}: {
  label: string;
  children: ReactNode;
  mobileLayout?: "table" | "stacked";
}) {
  return (
    <div role="region" aria-label={label} tabIndex={0} className={REPORT_REGION}>
      <table
        role="table"
        className={cn(REPORT_TABLE, mobileLayout === "stacked" && REPORT_TABLE_STACKED)}
      >
        {children}
      </table>
    </div>
  );
}

export function ReportHead({ children }: { children: ReactNode }) {
  return (
    <thead role="rowgroup" className="bg-mist">
      {children}
    </thead>
  );
}

export function ReportBody({ children }: { children: ReactNode }) {
  return <tbody role="rowgroup">{children}</tbody>;
}

export function ReportRow({ children }: { children: ReactNode }) {
  return (
    <tr role="row" className={REPORT_ROW}>
      {children}
    </tr>
  );
}

export function ReportHeaderCell({
  className,
  children,
}: {
  className?: string;
  children: ReactNode;
}) {
  return (
    <th role="columnheader" scope="col" className={cn(REPORT_HEADER_CELL, className)}>
      {children}
    </th>
  );
}

export function ReportCell({
  label,
  className,
  children,
}: {
  label?: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <td role="cell" data-label={label} className={cn(REPORT_CELL, className)}>
      {label ? (
        <span aria-hidden="true" className={REPORT_CAPTION}>
          {label}
        </span>
      ) : null}
      <div className={LONG_TEXT}>{children}</div>
    </td>
  );
}

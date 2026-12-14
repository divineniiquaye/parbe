/*
 * The roles below match the implicit ones on purpose. Below md, `display: block` removes the
 * implicit table roles in Chromium and WebKit, so they are restated. These two rules flag that
 * restatement, so they are off for this file only.
 *
 * The table's scroll container takes tabIndex 0 on purpose: a scrollable region must be reachable by
 * keyboard (axe `scrollable-region-focusable`), so a narrow table can be scrolled without a mouse.
 * It is a named region (role and aria-label), so the rule about tabIndex on non-interactive elements
 * is off here too.
 */
/* oxlint-disable jsx-a11y/no-redundant-roles, jsx-a11y/no-interactive-element-to-noninteractive-role, jsx-a11y/no-noninteractive-tabindex */
import type {
  ComponentPropsWithRef,
  ReactNode,
  Ref,
  TdHTMLAttributes,
  ThHTMLAttributes,
} from "react";

import { cn } from "./cn";

export function Table({
  label,
  className,
  children,
  ...rest
}: ComponentPropsWithRef<"div"> & { label: string }) {
  return (
    <div
      role="region"
      aria-label={label}
      tabIndex={0}
      className="w-full overflow-x-auto rounded-card-sm bg-paper focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay max-xl:rounded-none max-xl:bg-transparent"
      {...rest}
    >
      <table
        role="table"
        className={cn(
          "w-full table-auto border-collapse font-sans text-body-sm text-ink max-xl:block",
          "max-xl:[&_thead]:sr-only max-xl:[&_tbody]:block max-xl:[&_tbody]:w-full",
          className,
        )}
      >
        {children}
      </table>
    </div>
  );
}

export function THead({ className, ...rest }: ComponentPropsWithRef<"thead">) {
  return <thead role="rowgroup" className={cn("bg-mist", className)} {...rest} />;
}

export function TBody({ className, ...rest }: ComponentPropsWithRef<"tbody">) {
  return <tbody role="rowgroup" className={className} {...rest} />;
}

export function TRow({ className, ...rest }: ComponentPropsWithRef<"tr">) {
  return (
    <tr
      role="row"
      className={cn(
        "h-[52px] border-b border-mortar hover:bg-mist last:border-b-0 max-xl:mb-4 max-xl:flex max-xl:h-auto max-xl:w-full max-xl:flex-col max-xl:rounded-card-sm max-xl:border max-xl:border-mortar max-xl:bg-paper max-xl:last:border-b max-xl:p-5 max-xl:hover:bg-paper",
        className,
      )}
      {...rest}
    />
  );
}

export type TCellProps = {
  header?: boolean;
  label?: string;
  children?: ReactNode;
  className?: string;
  ref?: Ref<HTMLTableCellElement>;
} & ThHTMLAttributes<HTMLTableCellElement> &
  TdHTMLAttributes<HTMLTableCellElement>;

export function TCell({ header = false, label, className, children, ...rest }: TCellProps) {
  const base = "px-4 text-left align-middle";
  if (header) {
    return (
      <th
        role="columnheader"
        scope="col"
        className={cn(
          base,
          "h-11 font-mono text-caption font-normal uppercase text-slate",
          className,
        )}
        {...rest}
      >
        {children}
      </th>
    );
  }
  return (
    <td
      role="cell"
      data-label={label}
      className={cn(
        base,
        "py-2 max-xl:grid max-xl:items-baseline max-xl:gap-x-4 max-xl:px-0 max-xl:py-2",
        label ? "max-xl:grid-cols-[6rem_minmax(0,1fr)]" : "max-xl:grid-cols-1",
        className,
      )}
      {...rest}
    >
      {label ? (
        <span className="hidden font-mono text-caption uppercase text-slate max-xl:block">
          {label}
        </span>
      ) : null}
      <div className={cn("min-w-0 break-words", label && "max-xl:col-start-2")}>{children}</div>
    </td>
  );
}

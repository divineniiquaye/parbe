import Link from "next/link";
import type { ReactNode } from "react";

import { DisplayHeading, MonoLabel } from "@superhost/ui";

export interface Crumb {
  label: string;
  href?: string;
}

// Shared empty list for pages without a breadcrumb (react-perf flags `[]` written in JSX).
const NO_CRUMBS: Crumb[] = [];

export function PageHeader({
  crumbs = NO_CRUMBS,
  title,
  actions,
}: {
  crumbs?: Crumb[];
  title: string;
  actions?: ReactNode;
}) {
  return (
    <header className="mb-8 flex flex-col gap-4 md:flex-row md:items-end md:justify-between md:gap-6">
      <div className="min-w-0">
        {crumbs.length > 0 ? (
          <nav aria-label="Breadcrumb">
            <ol className="m-0 flex list-none flex-wrap items-center gap-x-2 p-0">
              {crumbs.map((crumb, index) => (
                <li key={crumb.label} className="flex items-center gap-x-2">
                  {crumb.href ? (
                    <MonoLabel>
                      <Link
                        href={crumb.href}
                        className="inline-flex min-h-11 items-center text-slate underline-offset-4 hover:text-ink hover:underline"
                      >
                        {crumb.label}
                      </Link>
                    </MonoLabel>
                  ) : (
                    <MonoLabel className="text-ink">{crumb.label}</MonoLabel>
                  )}
                  {index < crumbs.length - 1 ? <MonoLabel aria-hidden="true">/</MonoLabel> : null}
                </li>
              ))}
            </ol>
          </nav>
        ) : null}
        <DisplayHeading
          as="h1"
          size="md"
          className="mt-2 break-words text-heading md:text-heading-lg"
        >
          {title}
        </DisplayHeading>
      </div>
      {actions ? <div className="flex flex-wrap items-center gap-3">{actions}</div> : null}
    </header>
  );
}

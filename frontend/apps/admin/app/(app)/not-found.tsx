import type { Metadata } from "next";

import { type Crumb, NotFoundPanel, PageHeader } from "@/features/shell";

export const metadata: Metadata = { title: "Not found" };

// Constant breadcrumb: react-perf (jsx-no-new-array-as-prop) flags literals made in the render.
const NOT_FOUND_CRUMBS: Crumb[] = [{ label: "Not found" }];

export default function NotFound() {
  return (
    <>
      <PageHeader crumbs={NOT_FOUND_CRUMBS} title="Not found" />
      <NotFoundPanel />
    </>
  );
}

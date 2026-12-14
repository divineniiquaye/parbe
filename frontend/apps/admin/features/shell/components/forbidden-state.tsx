import Link from "next/link";

import { ButtonLink, EmptyState } from "@superhost/ui";

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const BACK_TO_DASHBOARD = (
  <ButtonLink as={Link} href="/dashboard" variant="ghost" size="sm">
    Back to dashboard
  </ButtonLink>
);

export function ForbiddenState({ what = "this page" }: { what?: string }) {
  return (
    <EmptyState label="No access" action={BACK_TO_DASHBOARD}>
      Your role cannot open {what}. Ask an owner, admin or manager if you need access.
    </EmptyState>
  );
}

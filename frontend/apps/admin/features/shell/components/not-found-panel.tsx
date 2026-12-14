import Link from "next/link";

import { ButtonLink, EmptyState } from "@superhost/ui";

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const BACK_TO_DASHBOARD = (
  <ButtonLink as={Link} href="/dashboard" variant="ghost" size="sm">
    Back to dashboard
  </ButtonLink>
);

export function NotFoundPanel() {
  return (
    <EmptyState label="Not found" action={BACK_TO_DASHBOARD}>
      That page does not exist, or you cannot see it.
    </EmptyState>
  );
}

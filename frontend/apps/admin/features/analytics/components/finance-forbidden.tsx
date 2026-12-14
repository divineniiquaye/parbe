import Link from "next/link";

import { ButtonLink, EmptyState } from "@superhost/ui";

import { FINANCE_FORBIDDEN } from "../finance";

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const BACK_TO_DASHBOARD = (
  <ButtonLink as={Link} href="/dashboard" variant="ghost" size="sm">
    Back to dashboard
  </ButtonLink>
);

export function FinanceForbidden() {
  return (
    <EmptyState label="No access" action={BACK_TO_DASHBOARD}>
      {FINANCE_FORBIDDEN}
    </EmptyState>
  );
}

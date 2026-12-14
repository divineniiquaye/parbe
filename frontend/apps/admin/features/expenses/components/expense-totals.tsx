import { formatMoney } from "@/lib/money";
import { Card, MonoLabel } from "@superhost/ui";
import {
  EXPENSE_GROUP_LABEL,
  type ExpenseCurrencyTotals,
  type ExpenseSummary,
} from "@superhost/validation";

const GROUP_ORDER = ["bill", "repair", "supply", "other"] as const;

export function ExpenseTotals({ summary }: { summary: ExpenseSummary }) {
  if (summary.byCurrency.length === 0) return null;
  return (
    <section aria-label="Totals per currency" className="flex flex-col gap-3">
      {summary.byCurrency.map((row) => (
        <TotalsRow key={row.currency} row={row} />
      ))}
    </section>
  );
}

function TotalsRow({ row }: { row: ExpenseCurrencyTotals }) {
  return (
    <Card size="sm" className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
      <div className="min-w-0">
        <MonoLabel>{row.currency} spent in this period</MonoLabel>
        <p className="m-0 font-mono text-subheading-lg text-ink">
          {formatMoney(row.totalMinor, row.currency)}
        </p>
      </div>
      <dl className="m-0 grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-4">
        {GROUP_ORDER.map((group) => (
          <div key={group} className="flex min-w-0 flex-col gap-1">
            <dt>
              <MonoLabel>{EXPENSE_GROUP_LABEL[group]}</MonoLabel>
            </dt>
            <dd className="m-0 font-mono text-body-sm text-ink">
              {formatMoney(row.byGroup[group], row.currency)}
            </dd>
          </div>
        ))}
      </dl>
    </Card>
  );
}

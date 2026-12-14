import Link from "next/link";

import { formatDay } from "@/lib/dates";
import { MonoLabel } from "@superhost/ui";
import type { CleaningTask } from "@superhost/validation";

export function TaskCard({ task }: { task: CleaningTask }) {
  const initials = (task.assignee?.name ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word.charAt(0))
    .join("");
  return (
    <Link
      href={`/cleaning/${task.id}`}
      className="group flex min-h-11 flex-col gap-3 rounded-card-sm bg-paper p-4 transition-transform duration-fast ease-out-quart hover:-translate-y-0.5 motion-reduce:transition-none motion-reduce:hover:translate-y-0"
    >
      <div className="flex items-start justify-between gap-3">
        <span className="min-w-0 truncate font-sans text-body font-medium text-ink">
          {task.property.name}
        </span>
        <span
          aria-label={task.assignee ? `Cleaner ${task.assignee.name}` : "Unassigned"}
          className="flex size-8 shrink-0 items-center justify-center rounded-btn-sm bg-sandy font-mono text-caption uppercase text-ink"
        >
          {task.assignee ? initials || "?" : "—"}
        </span>
      </div>
      <MonoLabel>
        {formatDay(task.scheduledFor)} · {task.progress.done}/{task.progress.total} done
        {task.kind === "adhoc" ? " · extra" : ""}
      </MonoLabel>
      {task.nextCheckIn ? <MonoLabel>Next guest {formatDay(task.nextCheckIn)}</MonoLabel> : null}
    </Link>
  );
}

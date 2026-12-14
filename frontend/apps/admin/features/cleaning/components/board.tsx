import { EmptyState, MonoLabel, SectionHeading } from "@superhost/ui";
import type { CleaningStatus, CleaningTask } from "@superhost/validation";

import { TaskCard } from "./task-card";

const COLUMNS: { status: CleaningStatus; label: string }[] = [
  { status: "scheduled", label: "Scheduled" },
  { status: "in_progress", label: "In progress" },
  { status: "issue", label: "Issue" },
  { status: "done", label: "Done" },
];

export function Board({ tasks }: { tasks: CleaningTask[] }) {
  if (tasks.length === 0) {
    return (
      <EmptyState label="Nothing scheduled" action={null}>
        No cleans in this window. Checkouts create them, or add one with the button above.
      </EmptyState>
    );
  }
  return (
    <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
      {COLUMNS.map((column) => {
        const items = tasks.filter((task) => task.status === column.status);
        return (
          <section
            key={column.status}
            aria-labelledby={`col-${column.status}`}
            className="flex min-w-0 flex-col gap-3 rounded-card-sm bg-mist p-3"
          >
            <div className="flex items-center justify-between gap-2 px-1">
              <SectionHeading
                as="h2"
                id={`col-${column.status}`}
                className="text-subheading md:text-subheading"
              >
                {column.label}
              </SectionHeading>
              <MonoLabel>{items.length}</MonoLabel>
            </div>
            {items.length === 0 ? (
              <p className="m-0 rounded-btn-sm border border-dashed border-mortar p-4 font-sans text-body-sm text-slate">
                Nothing here.
              </p>
            ) : (
              items.map((task) => <TaskCard key={task.id} task={task} />)
            )}
          </section>
        );
      })}
    </div>
  );
}

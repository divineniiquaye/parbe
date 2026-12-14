import Link from "next/link";

import { formatDay } from "@/lib/dates";
import { StatusPill } from "@superhost/ui";
import type { CleaningTask, Ticket } from "@superhost/validation";

export function CleaningRows({ tasks, emptyText }: { tasks: CleaningTask[]; emptyText: string }) {
  if (tasks.length === 0) {
    return (
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        {emptyText}
      </p>
    );
  }
  return (
    <ul className="m-0 flex list-none flex-col p-0">
      {tasks.map((task) => (
        <li key={task.id} className="border-t border-mortar first:border-t-0">
          <Link
            href={`/cleaning/${task.id}`}
            className="-mx-2 flex min-h-11 flex-col gap-2 rounded-btn-sm px-2 py-3 hover:bg-mist md:flex-row md:items-center md:justify-between"
          >
            <span className="min-w-0">
              <span className="block truncate font-sans text-body font-medium text-ink">
                {task.property.name}
              </span>
              <span className="block font-mono text-caption uppercase text-slate">
                {formatDay(task.scheduledFor)} · {task.progress.done}/{task.progress.total} done
                {task.assignee ? ` · ${task.assignee.name}` : " · unassigned"}
              </span>
            </span>
            <StatusPill domain="cleaning.status" status={task.status} />
          </Link>
        </li>
      ))}
    </ul>
  );
}

export function TicketRows({ tickets, emptyText }: { tickets: Ticket[]; emptyText: string }) {
  if (tickets.length === 0) {
    return (
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        {emptyText}
      </p>
    );
  }
  return (
    <ul className="m-0 flex list-none flex-col p-0">
      {tickets.map((ticket) => (
        <li key={ticket.id} className="border-t border-mortar first:border-t-0">
          <Link
            href={`/maintenance/${ticket.id}`}
            className="-mx-2 flex min-h-11 flex-col gap-2 rounded-btn-sm px-2 py-3 hover:bg-mist md:flex-row md:items-center md:justify-between"
          >
            <span className="min-w-0">
              <span className="block truncate font-sans text-body font-medium text-ink">
                {ticket.title}
              </span>
              <span className="block font-mono text-caption uppercase text-slate">
                {ticket.property.name}
                {ticket.assignee ? ` · ${ticket.assignee.name}` : " · unassigned"}
              </span>
            </span>
            <span className="flex flex-wrap gap-2">
              <StatusPill domain="ticket.priority" status={ticket.priority} />
              <StatusPill domain="ticket.status" status={ticket.status} />
            </span>
          </Link>
        </li>
      ))}
    </ul>
  );
}

import type { Metadata } from "next";
import { notFound } from "next/navigation";

import {
  assignCleaningTaskAction,
  AssignSelect,
  Checklist,
  StatusActions,
} from "@/features/cleaning";
import { getCleaningTask, listCleaners } from "@/features/cleaning/server";
import { VaultCard } from "@/features/properties";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { UploadsPanel } from "@/features/uploads";
import { bindFirst } from "@/lib/bind";
import { formatDate, formatDay } from "@/lib/dates";
import { getOrgContext } from "@/lib/org";
import { canManage, canSeeCleaning } from "@/lib/roles";
import { Card, EmptyState, MonoLabel, SectionHeading, StatusPill } from "@superhost/ui";
import { uuid } from "@superhost/validation";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  if (!uuid.safeParse(id).success) return { title: "Clean" };
  if (!canSeeCleaning((await getOrgContext()).role)) return { title: "Cleaning" };
  const task = await getCleaningTask(id);
  return { title: task ? `Clean at ${task.property.name}` : "Clean" };
}

type Cleaner = Awaited<ReturnType<typeof listCleaners>>[number];

function cleaningCrumbs(propertyName: string): Crumb[] {
  return [{ label: "Cleaning", href: "/cleaning" }, { label: propertyName }];
}

function toCleanerOptions(cleaners: Cleaner[]) {
  return cleaners.map((cleaner) => ({ userId: cleaner.userId, name: cleaner.name }));
}

export default async function CleaningTaskPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (!uuid.safeParse(id).success) notFound();

  const context = await getOrgContext();
  if (!canSeeCleaning(context.role)) {
    return (
      <>
        <PageHeader title="Cleaning" />
        <ForbiddenState what="cleaning" />
      </>
    );
  }
  const task = await getCleaningTask(id);
  const manager = canManage(context.role);
  const crumbs = cleaningCrumbs(task?.property.name ?? "Clean");

  if (!task) {
    return (
      <>
        <PageHeader crumbs={crumbs} title="Not found" />
        <EmptyState label="Not found" action={null}>
          This clean does not exist, or it is not assigned to you.
        </EmptyState>
      </>
    );
  }

  const mine = task.assignee?.userId === context.me.user.id;
  const canChange = manager || mine;
  const cleaners = manager ? await listCleaners() : [];
  const checklistComplete = task.items.length > 0 && task.items.every((item) => item.done);

  return (
    <>
      <PageHeader crumbs={crumbs} title={task.property.name} />

      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
        <div className="flex min-w-0 flex-col gap-6">
          <Card size="sm" className="flex flex-col gap-5">
            <div className="flex flex-wrap items-center gap-3">
              <StatusPill domain="cleaning.status" status={task.status} />
              <MonoLabel>
                {formatDay(task.scheduledFor, { weekday: "long", day: "numeric", month: "long" })}
              </MonoLabel>
              {task.kind === "adhoc" ? <MonoLabel>Extra clean</MonoLabel> : null}
            </div>

            <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
              <Field label="Check-out">{task.property.checkOutTime}</Field>
              <Field label="Next check-in">
                {task.nextCheckIn
                  ? `${formatDate(task.nextCheckIn)} · ${task.property.checkInTime}`
                  : "No guest booked"}
              </Field>
              <Field label="Address">
                {[
                  task.property.address.line1,
                  task.property.address.city,
                  task.property.address.region,
                ]
                  .filter(Boolean)
                  .join(", ") || "Not set"}
              </Field>
              <Field label="Cleaner">{task.assignee?.name ?? "Unassigned"}</Field>
            </dl>

            {task.notes ? (
              <p className="m-0 whitespace-pre-line font-sans text-body text-ink">{task.notes}</p>
            ) : null}
            {task.status === "issue" && task.issueNote ? (
              <p
                role="status"
                className="m-0 rounded-btn-sm bg-clay p-3 font-sans text-body-sm text-paper"
              >
                Issue: {task.issueNote}
              </p>
            ) : null}

            {canChange ? (
              <StatusActions
                task={task}
                canReopen={manager}
                checklistComplete={checklistComplete}
              />
            ) : null}

            {manager ? (
              <div className="border-t border-mortar pt-5">
                <AssignSelect
                  current={task.assignee?.userId ?? null}
                  cleaners={toCleanerOptions(cleaners)}
                  action={bindFirst(assignCleaningTaskAction, task.id)}
                />
              </div>
            ) : null}
          </Card>

          <Card size="sm" className="flex flex-col gap-4">
            <div className="flex items-center justify-between gap-3">
              <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                Checklist
              </SectionHeading>
              <MonoLabel>
                {task.progress.done}/{task.progress.total} done
              </MonoLabel>
            </div>
            <Checklist taskId={task.id} items={task.items} editable={canChange} />
          </Card>
        </div>

        <div className="flex flex-col gap-6">
          {task.property.access.visible ? (
            <VaultCard
              wifiPassword={task.property.access.wifiPassword}
              doorCode={task.property.access.doorCode}
            />
          ) : (
            <Card size="sm">
              <MonoLabel>Access is shared when you are assigned to this property.</MonoLabel>
            </Card>
          )}

          <UploadsPanel
            orgId={context.orgId}
            entityType="cleaning_task"
            entityId={task.id}
            currentUserId={context.me.user.id}
            canManage={manager}
            canUpload={canChange}
            title="Photos"
          />
        </div>
      </div>
    </>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0 font-sans text-body text-ink">{children}</dd>
    </div>
  );
}

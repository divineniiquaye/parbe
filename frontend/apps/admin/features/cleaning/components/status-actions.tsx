"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";

import {
  Button,
  buttonClass,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  toastManager,
} from "@superhost/ui";
import type { CleaningStatus, CleaningTask } from "@superhost/validation";

import { setCleaningStatusAction } from "../actions";
import { ReportIssueDialog } from "./report-issue-dialog";

export function StatusActions({
  task,
  canReopen,
  checklistComplete,
}: {
  task: CleaningTask;
  canReopen: boolean;
  checklistComplete: boolean;
}) {
  const router = useRouter();
  const [pending, startTransition] = useTransition();
  const [issueOpen, setIssueOpen] = useState(false);
  const status: CleaningStatus = task.status;

  const move = useCallback(
    (next: "scheduled" | "in_progress" | "done") => {
      startTransition(async () => {
        const result = await setCleaningStatusAction(task.id, next);
        if (result.ok) {
          toastManager.add({ title: `Marked ${next.replaceAll("_", " ")}`, type: "success" });
          router.refresh();
        } else {
          toastManager.add({
            title: "Could not change status",
            description: result.error,
            type: "error",
            priority: "high",
          });
        }
      });
    },
    [router, task.id],
  );

  // Named handlers: react-perf (jsx-no-new-function-as-prop) flags arrows written in the JSX.
  const startCleaning = useCallback(() => move("in_progress"), [move]);
  const markDone = useCallback(() => move("done"), [move]);

  const canStart = status === "scheduled" || status === "issue";
  const canFinish = status === "in_progress";
  const canIssue = status === "scheduled" || status === "in_progress";
  const reopen = status === "done" && canReopen;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap gap-3">
        {canStart ? (
          <Button loading={pending} onClick={startCleaning}>
            {status === "issue" ? "Resume" : "Start cleaning"}
          </Button>
        ) : null}
        {canFinish ? (
          <Button loading={pending} disabled={!checklistComplete} onClick={markDone}>
            Mark done
          </Button>
        ) : null}
        {reopen ? (
          <Button variant="ghost" loading={pending} onClick={startCleaning}>
            Reopen
          </Button>
        ) : null}
        {canIssue ? (
          <Dialog open={issueOpen} onOpenChange={setIssueOpen}>
            <DialogTrigger className={buttonClass({ variant: "danger" })}>
              Report issue
            </DialogTrigger>
            <DialogContent>
              <DialogTitle>Report an issue</DialogTitle>
              <DialogDescription>
                Say what is wrong. The task waits as an issue, and a maintenance ticket opens for
                it.
              </DialogDescription>
              <ReportIssueDialog taskId={task.id} />
              <DialogClose className="sr-only">Close</DialogClose>
            </DialogContent>
          </Dialog>
        ) : null}
      </div>
      {canFinish && !checklistComplete ? (
        <p className="m-0 font-sans text-body-sm text-slate">
          Finish every checklist item before marking this done.
        </p>
      ) : null}
    </div>
  );
}

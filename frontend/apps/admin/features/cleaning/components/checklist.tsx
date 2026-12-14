"use client";

import { useRouter } from "next/navigation";
import { useCallback, useOptimistic, useTransition } from "react";

import { Checkbox, toastManager } from "@superhost/ui";
import type { CleaningItem } from "@superhost/validation";

import { setChecklistItemAction } from "../actions";

export function Checklist({
  taskId,
  items,
  editable,
}: {
  taskId: string;
  items: CleaningItem[];
  editable: boolean;
}) {
  const router = useRouter();
  const [, startTransition] = useTransition();
  const [shown, setShown] = useOptimistic(items, (current, change: { id: string; done: boolean }) =>
    current.map((item) => (item.id === change.id ? { ...item, done: change.done } : item)),
  );

  const toggle = useCallback(
    (item: CleaningItem, done: boolean) => {
      startTransition(async () => {
        setShown({ id: item.id, done });
        const result = await setChecklistItemAction(taskId, item.id, done);
        if (!result.ok) {
          toastManager.add({
            title: "Could not update the item",
            description: result.error,
            type: "error",
          });
        }
        router.refresh();
      });
    },
    [router, setShown, taskId],
  );

  if (shown.length === 0) {
    return <p className="m-0 font-sans text-body-sm text-slate">No checklist for this task.</p>;
  }

  return (
    <ol className="m-0 flex list-none flex-col p-0">
      {shown.map((item) => (
        <ChecklistRow key={item.id} item={item} disabled={!editable} onToggle={toggle} />
      ))}
    </ol>
  );
}

function ChecklistRow({
  item,
  disabled,
  onToggle,
}: {
  item: CleaningItem;
  disabled: boolean;
  onToggle: (item: CleaningItem, done: boolean) => void;
}) {
  const onCheckedChange = useCallback(
    (checked: boolean) => onToggle(item, checked),
    [item, onToggle],
  );
  const onTextClick = useCallback(() => onToggle(item, !item.done), [item, onToggle]);
  return (
    <li className="flex min-h-11 items-center gap-4 border-t border-mortar py-2 first:border-t-0">
      <Checkbox
        aria-label={item.label}
        checked={item.done}
        disabled={disabled}
        onCheckedChange={onCheckedChange}
      />
      <button
        type="button"
        disabled={disabled}
        onClick={onTextClick}
        className={
          item.done
            ? "min-h-11 flex-1 text-left font-sans text-body text-slate line-through disabled:cursor-not-allowed"
            : "min-h-11 flex-1 text-left font-sans text-body text-ink disabled:cursor-not-allowed"
        }
      >
        {item.label}
      </button>
    </li>
  );
}

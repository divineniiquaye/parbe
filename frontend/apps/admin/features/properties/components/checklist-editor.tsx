"use client";

import { ArrowDown, ArrowUp, Plus, Trash2 } from "lucide-react";
import {
  type ChangeEvent,
  type KeyboardEvent,
  startTransition,
  useActionState,
  useCallback,
  useEffect,
  useState,
} from "react";

import type { ActionResult } from "@/lib/action-result";
import { Button, Field, FieldLabel, Input, MonoLabel, toastManager } from "@superhost/ui";
import type { ChecklistItem } from "@superhost/validation";

type Row = { key: string; label: string };

let counter = 0;
const nextKey = () => {
  counter += 1;
  return `row-${counter}`;
};

export function ChecklistEditor({
  items,
  action,
}: {
  items: ChecklistItem[];
  action: (previous: ActionResult | null, formData: FormData) => Promise<ActionResult>;
}) {
  const [rows, setRows] = useState<Row[]>(() =>
    items.map((item) => ({ key: nextKey(), label: item.label })),
  );
  const [draft, setDraft] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);
  const [state, formAction, pending] = useActionState<ActionResult | null, FormData>(action, null);

  useEffect(() => {
    if (state?.ok) toastManager.add({ title: "Checklist saved", type: "success" });
  }, [state]);

  const serverError = state && !state.ok ? state.error : null;
  const error = localError ?? serverError;

  const add = useCallback(() => {
    const label = draft.trim();
    if (!label) return;
    if (rows.length >= 50) {
      setLocalError("A checklist can hold at most 50 items.");
      return;
    }
    setRows((current) => [...current, { key: nextKey(), label }]);
    setDraft("");
    setLocalError(null);
  }, [draft, rows.length]);

  // Row handlers are stable callbacks, so each row can receive them without new closures.
  const changeLabel = useCallback((key: string, label: string) => {
    setRows((current) => current.map((item) => (item.key === key ? { ...item, label } : item)));
  }, []);

  const removeRow = useCallback((key: string) => {
    setRows((current) => current.filter((item) => item.key !== key));
  }, []);

  const move = useCallback((index: number, delta: -1 | 1) => {
    setRows((current) => {
      const target = index + delta;
      if (target < 0 || target >= current.length) return current;
      const next = [...current];
      const [moved] = next.splice(index, 1);
      if (moved) next.splice(target, 0, moved);
      return next;
    });
  }, []);

  const save = useCallback(() => {
    if (rows.some((row) => row.label.trim() === "")) {
      setLocalError("Every item needs a label, or remove it.");
      return;
    }
    setLocalError(null);
    const data = new FormData();
    data.set(
      "payload",
      JSON.stringify({ items: rows.map((row) => ({ label: row.label.trim() })) }),
    );
    startTransition(() => formAction(data));
  }, [formAction, rows]);

  const onDraftChange = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    setDraft(event.target.value);
  }, []);

  const onDraftKeyDown = useCallback(
    (event: KeyboardEvent<HTMLInputElement>) => {
      if (event.key === "Enter") {
        event.preventDefault();
        add();
      }
    },
    [add],
  );

  return (
    <div className="flex flex-col gap-5">
      {rows.length === 0 ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          No checklist items yet. Add the jobs every turnover needs, such as strip beds or check the
          fridge.
        </p>
      ) : (
        <ol className="m-0 flex list-none flex-col gap-2 p-0">
          {rows.map((row, index) => (
            <ChecklistEditorRow
              key={row.key}
              row={row}
              index={index}
              count={rows.length}
              onLabelChange={changeLabel}
              onMove={move}
              onRemove={removeRow}
            />
          ))}
        </ol>
      )}

      <Field>
        <FieldLabel>Add an item</FieldLabel>
        <div className="flex gap-2">
          <Input
            value={draft}
            maxLength={200}
            placeholder="Strip beds"
            onChange={onDraftChange}
            onKeyDown={onDraftKeyDown}
          />
          <Button variant="ghost" onClick={add} className="shrink-0">
            <Plus aria-hidden="true" size={16} strokeWidth={1.5} />
            Add
          </Button>
        </div>
      </Field>

      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {error}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-mortar pt-4">
        <MonoLabel>{rows.length} of 50 items</MonoLabel>
        <Button loading={pending} onClick={save}>
          Save checklist
        </Button>
      </div>
    </div>
  );
}

function ChecklistEditorRow({
  row,
  index,
  count,
  onLabelChange,
  onMove,
  onRemove,
}: {
  row: Row;
  index: number;
  count: number;
  onLabelChange: (key: string, label: string) => void;
  onMove: (index: number, delta: -1 | 1) => void;
  onRemove: (key: string) => void;
}) {
  const onChange = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => onLabelChange(row.key, event.target.value),
    [onLabelChange, row.key],
  );
  const moveUp = useCallback(() => onMove(index, -1), [onMove, index]);
  const moveDown = useCallback(() => onMove(index, 1), [onMove, index]);
  const remove = useCallback(() => onRemove(row.key), [onRemove, row.key]);

  return (
    <li className="flex items-center gap-2">
      <MonoLabel className="w-8 shrink-0 text-right">
        {String(index + 1).padStart(2, "0")}
      </MonoLabel>
      <Input
        aria-label={`Checklist item ${index + 1}`}
        value={row.label}
        maxLength={200}
        onChange={onChange}
      />
      <Button
        variant="ghost"
        size="sm"
        aria-label={`Move item ${index + 1} up`}
        disabled={index === 0}
        onClick={moveUp}
        className="size-11 shrink-0 px-0"
      >
        <ArrowUp aria-hidden="true" size={16} strokeWidth={1.5} />
      </Button>
      <Button
        variant="ghost"
        size="sm"
        aria-label={`Move item ${index + 1} down`}
        disabled={index === count - 1}
        onClick={moveDown}
        className="size-11 shrink-0 px-0"
      >
        <ArrowDown aria-hidden="true" size={16} strokeWidth={1.5} />
      </Button>
      <Button
        variant="ghost"
        size="sm"
        aria-label={`Remove item ${index + 1}`}
        onClick={remove}
        className="size-11 shrink-0 px-0"
      >
        <Trash2 aria-hidden="true" size={16} strokeWidth={1.5} />
      </Button>
    </li>
  );
}

"use client";

import { useCallback, useMemo, useState } from "react";

import { Combobox, ComboboxContent, ComboboxInput, ComboboxItem } from "@superhost/ui";
import type { ChatCannedReply } from "@superhost/validation";

/*
 * The composer's Canned replies Combobox (design-tokens.md §8.8): picking one inserts its body into
 * the message. The list stays searchable; selecting closes the popup and remounts the input so the
 * next pick starts from an empty search.
 */

interface ReplyItem {
  value: string;
  label: string;
  body: string;
}

export function CannedRepliesPicker({
  replies,
  onInsert,
}: {
  replies: readonly ChatCannedReply[];
  onInsert: (body: string) => void;
}) {
  const [version, setVersion] = useState(0);

  const items = useMemo<ReplyItem[]>(
    () =>
      replies.map((reply) => ({
        value: reply.id,
        label: reply.title,
        body: reply.body,
      })),
    [replies],
  );

  const choose = useCallback(
    (item: ReplyItem | null) => {
      if (!item) return;
      onInsert(item.body);
      setVersion((current) => current + 1);
    },
    [onInsert],
  );

  if (items.length === 0) return null;

  return (
    <div className="min-w-0 flex-1 sm:max-w-72">
      <Combobox<ReplyItem> key={version} items={items} defaultValue={null} onValueChange={choose}>
        <ComboboxInput
          placeholder="Canned replies"
          aria-label="Insert a canned reply"
          autoComplete="off"
        />
        <ComboboxContent emptyText="No canned replies">
          {items.map((item) => (
            <ComboboxItem key={item.value} value={item}>
              {item.label}
            </ComboboxItem>
          ))}
        </ComboboxContent>
      </Combobox>
    </div>
  );
}

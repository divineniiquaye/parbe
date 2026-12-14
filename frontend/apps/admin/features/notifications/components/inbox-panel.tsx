"use client";

import { useCallback, useState } from "react";

import { Button, EmptyState, MonoLabel } from "@superhost/ui";

import { loadInboxAction, markReadAction } from "../actions";
import { applyRead, applyReadAll, mergePage } from "../feed";
import type { InAppNotification, InboxPage } from "../types";
import { NotificationRow } from "./notification-row";

/*
 * The Inbox tab (design-tokens.md §9.6): the same rows as the bell, every row the member has, newest
 * first, with Load more and Mark all as read. The first page comes from the server; later pages and
 * every change to a row come from server actions.
 */

const PAGE = 20;
const READ_FAILED = "Could not mark that as read. Try again.";
const LOAD_FAILED = "Could not load more notifications. Try again.";

export function InboxPanel({ initial, emptyText }: { initial: InboxPage; emptyText: string }) {
  const [items, setItems] = useState<InAppNotification[]>(initial.data);
  const [cursor, setCursor] = useState<string | null>(initial.nextCursor);
  const [unread, setUnread] = useState(initial.unreadCount);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const readOne = useCallback(async (item: InAppNotification) => {
    setError(null);
    setItems((current) => applyRead(current, [item.id], new Date().toISOString()));
    const result = await markReadAction({ ids: [item.id] }).catch(() => null);
    if (result?.ok) {
      setUnread(result.data.unreadCount);
      return;
    }
    setItems((current) =>
      current.map((row) => (row.id === item.id ? { ...row, readAt: null } : row)),
    );
    setError(READ_FAILED);
  }, []);

  const readAll = useCallback(async () => {
    setBusy(true);
    setError(null);
    const result = await markReadAction({ all: true }).catch(() => null);
    setBusy(false);
    if (!result?.ok) {
      setError(READ_FAILED);
      return;
    }
    setUnread(result.data.unreadCount);
    setItems((current) => applyReadAll(current, new Date().toISOString()));
  }, []);

  const loadMore = useCallback(async () => {
    if (!cursor) return;
    setBusy(true);
    setError(null);
    const result = await loadInboxAction({ limit: PAGE, cursor }).catch(() => null);
    setBusy(false);
    if (!result?.ok) {
      setError(LOAD_FAILED);
      return;
    }
    setItems((current) => mergePage(current, result.data));
    setCursor(result.data.nextCursor);
    setUnread(result.data.unreadCount);
  }, [cursor]);

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <MonoLabel>{unread} unread</MonoLabel>
        <Button variant="ghost" size="sm" disabled={busy || unread === 0} onClick={readAll}>
          Mark all as read
        </Button>
      </div>

      {error ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {error}
        </p>
      ) : null}

      {items.length === 0 ? (
        <EmptyState label="NOTIFICATIONS" action={null}>
          {emptyText}
        </EmptyState>
      ) : (
        <ul className="m-0 flex min-w-0 list-none flex-col rounded-card-sm bg-paper p-2 sm:p-3">
          {items.map((item) => (
            <li key={item.id} className="min-w-0 border-b border-mortar last:border-b-0">
              <NotificationRow item={item} onRead={readOne} />
            </li>
          ))}
        </ul>
      )}

      {cursor ? (
        <div>
          <Button variant="ghost" size="sm" disabled={busy} onClick={loadMore}>
            Load more
          </Button>
        </div>
      ) : null}
    </div>
  );
}

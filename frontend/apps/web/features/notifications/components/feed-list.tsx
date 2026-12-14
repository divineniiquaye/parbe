"use client";

import { useCallback, useState } from "react";
import { useEffect } from "react";

import { Button } from "@superhost/ui";

import { loadFeedAction, markReadAction } from "../actions";
import { applyRead, applyReadAll, mergePage, NO_NOTIFICATIONS, PAGE_ROWS } from "../feed";
import type { FeedPage, InAppNotification } from "../types";
import { publishUnread, subscribeUnread } from "../unread-events";
import { NotificationRow } from "./notification-row";

/*
 * The notifications list on `/account/notifications` (design-tokens.md §9.5): the first page from the
 * server, Load more for the rest, and Mark all as read. The same rows as the bell; the API decides them.
 */

export function FeedList({ initial }: { initial: FeedPage }) {
  const [items, setItems] = useState<InAppNotification[]>(initial.data);
  const [cursor, setCursor] = useState<string | null>(initial.nextCursor);
  const [unread, setUnread] = useState(initial.unreadCount);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // The bell's reads move this count too; the rows here stay as they are.
  useEffect(() => subscribeUnread(setUnread), []);

  const readOne = useCallback(async (item: InAppNotification) => {
    const at = new Date().toISOString();
    setItems((current) => applyRead(current, [item.id], at));
    const result = await markReadAction({ ids: [item.id] }).catch(() => null);
    if (result?.ok) {
      setUnread(result.data.unreadCount);
      publishUnread(result.data.unreadCount);
      return;
    }
    setItems((current) =>
      current.map((row) => (row.id === item.id ? { ...row, readAt: null } : row)),
    );
    setError("That did not save. Try again.");
  }, []);

  const readAll = useCallback(async () => {
    setError(null);
    const result = await markReadAction({ all: true }).catch(() => null);
    if (!result?.ok) {
      setError("Could not mark them as read. Try again.");
      return;
    }
    setUnread(result.data.unreadCount);
    publishUnread(result.data.unreadCount);
    setItems((current) => applyReadAll(current, new Date().toISOString()));
  }, []);

  const loadMore = useCallback(async () => {
    if (!cursor) return;
    setPending(true);
    setError(null);
    const result = await loadFeedAction({ limit: PAGE_ROWS, cursor }).catch(() => null);
    setPending(false);
    if (!result?.ok) {
      setError(result?.error ?? "Could not load more. Try again.");
      return;
    }
    setItems((current) => mergePage(current, result.data));
    setCursor(result.data.nextCursor);
    setUnread(result.data.unreadCount);
    publishUnread(result.data.unreadCount);
  }, [cursor]);

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="m-0 font-sans text-body-sm text-slate">
          {unread === 0 ? "Nothing unread." : `${unread} unread`}
        </p>
        <Button variant="link" size="sm" disabled={unread === 0} onClick={readAll}>
          Mark all as read
        </Button>
      </div>
      {items.length === 0 ? (
        <p className="m-0 font-sans text-body-sm text-slate">{NO_NOTIFICATIONS}</p>
      ) : (
        <ul className="m-0 flex list-none flex-col p-0">
          {items.map((item) => (
            <li key={item.id} className="border-b border-mortar last:border-b-0">
              <NotificationRow item={item} onRead={readOne} />
            </li>
          ))}
        </ul>
      )}
      {cursor ? (
        <div>
          <Button variant="ghost" size="sm" loading={pending} onClick={loadMore}>
            Load more
          </Button>
        </div>
      ) : null}
      {error ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {error}
        </p>
      ) : null}
    </div>
  );
}

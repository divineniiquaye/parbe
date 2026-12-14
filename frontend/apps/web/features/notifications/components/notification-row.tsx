"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { type MouseEvent, useCallback } from "react";

import { Button, cn } from "@superhost/ui";

import { safeLinkPath } from "../feed";
import { absoluteTime, relativeTime } from "../time";
import type { InAppNotification } from "../types";
import { useNow } from "../use-now";

/*
 * One row of the feed, the same in the bell and on the page (design-tokens.md §9.3, §9.5). A row whose
 * link is a path inside the website opens it: an unread row is marked read first, then the page
 * changes. Any other row can be marked read with its own button. Titles, bodies and times are text.
 */

export function NotificationRow({
  item,
  onRead,
  onNavigate,
}: {
  item: InAppNotification;
  onRead: (item: InAppNotification) => Promise<void>;
  onNavigate?: () => void;
}) {
  const router = useRouter();
  const now = useNow();
  const unread = item.readAt === null;
  const when = now ? relativeTime(item.createdAt, now) : absoluteTime(item.createdAt);
  const path = safeLinkPath(item.linkPath);

  const open = useCallback(
    (event: MouseEvent<HTMLAnchorElement>) => {
      // A read row is a plain link. An unread one is marked first, then the page changes.
      if (!unread || !path) return;
      event.preventDefault();
      void onRead(item).then(() => {
        onNavigate?.();
        router.push(path);
      });
    },
    [item, onNavigate, onRead, path, router, unread],
  );

  const markOnly = useCallback(() => void onRead(item), [item, onRead]);

  const content = (
    <>
      <span
        aria-hidden="true"
        className={cn(
          "mt-2 block size-2 shrink-0 rounded-full",
          unread ? "bg-clay" : "bg-transparent",
        )}
      />
      <span className="flex min-w-0 flex-1 flex-col gap-1">
        <span className="font-sans text-body-sm font-semibold text-ink">
          {unread ? <span className="sr-only">Unread: </span> : null}
          {item.title}
        </span>
        <span className="line-clamp-2 font-sans text-body-sm text-slate">{item.body}</span>
        <time dateTime={item.createdAt} className="font-mono text-caption text-slate">
          {when}
        </time>
      </span>
    </>
  );

  if (path) {
    return (
      <Link
        href={path}
        onClick={open}
        className="flex min-h-11 items-start gap-3 rounded-btn-sm px-2 py-3 hover:bg-mist"
      >
        {content}
      </Link>
    );
  }

  return (
    <div className="flex min-h-11 items-start gap-3 px-2 py-3">
      {content}
      {unread ? (
        <Button variant="link" size="sm" onClick={markOnly}>
          Mark as read
        </Button>
      ) : null}
    </div>
  );
}

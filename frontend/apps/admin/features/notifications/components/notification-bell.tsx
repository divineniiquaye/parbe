"use client";

import { Bell } from "lucide-react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  Button,
  ButtonLink,
  cn,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@superhost/ui";

import { loadInboxAction, markReadAction } from "../actions";
import { NO_NOTIFICATIONS } from "../audience";
import { announcement, applyRead, applyReadAll, bellBadge, unreadWords } from "../feed";
import type { InAppNotification } from "../types";
import { NotificationRow } from "./notification-row";

/*
 * The bell in the admin chrome (design-tokens.md §9.3): a Popover from 768 px beside the sidebar, a
 * bottom Sheet on phones. It reads the newest ten rows and the unread count with a server action on
 * open, on route change and every 60 seconds while the tab is visible. No socket (AGENTS.md §2.8).
 */

const POLL_MS = 60_000;
const BELL_ROWS = 10;

export function NotificationBell({
  variant,
  surface,
}: {
  variant: "popover" | "sheet";
  surface: "dark" | "light";
}) {
  const pathname = usePathname();
  const lastPath = useRef(pathname);
  const [unread, setUnread] = useState<number | null>(null);
  const [items, setItems] = useState<InAppNotification[]>([]);
  const [open, setOpen] = useState(false);
  const [announce, setAnnounce] = useState("");
  const countRef = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    const result = await loadInboxAction({ limit: BELL_ROWS }).catch(() => null);
    if (!result?.ok) return;
    const next = result.data.unreadCount;
    const said = announcement(countRef.current, next);
    if (said) setAnnounce(said);
    countRef.current = next;
    setUnread(next);
    setItems(result.data.data);
  }, []);

  // Refresh now and every minute while the tab is visible.
  useEffect(() => {
    void refresh();
    const onVisible = () => {
      if (document.visibilityState === "visible") void refresh();
    };
    const timer = window.setInterval(onVisible, POLL_MS);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [refresh]);

  // And again on every route change.
  useEffect(() => {
    if (lastPath.current === pathname) return;
    lastPath.current = pathname;
    void refresh();
  }, [pathname, refresh]);

  const onOpenChange = useCallback(
    (next: boolean) => {
      setOpen(next);
      if (next) void refresh();
    },
    [refresh],
  );

  const readOne = useCallback(async (item: InAppNotification) => {
    const at = new Date().toISOString();
    setItems((current) => applyRead(current, [item.id], at));
    const result = await markReadAction({ ids: [item.id] }).catch(() => null);
    if (result?.ok) {
      countRef.current = result.data.unreadCount;
      setUnread(result.data.unreadCount);
    } else {
      setItems((current) =>
        current.map((row) => (row.id === item.id ? { ...row, readAt: null } : row)),
      );
    }
  }, []);

  const readAll = useCallback(async () => {
    const result = await markReadAction({ all: true }).catch(() => null);
    if (!result?.ok) return;
    countRef.current = result.data.unreadCount;
    setUnread(result.data.unreadCount);
    setItems((current) => applyReadAll(current, new Date().toISOString()));
  }, []);

  const close = useCallback(() => setOpen(false), []);
  const badge = unread === null ? null : bellBadge(unread);
  const label = badge ? `Notifications, ${unreadWords(unread ?? 0)}` : "Notifications";

  const trigger = (
    <span className="relative inline-flex size-11 shrink-0 items-center justify-center">
      <Bell aria-hidden="true" size={20} strokeWidth={1.5} />
      {badge ? (
        <span
          aria-hidden="true"
          className="absolute -top-1 -right-1 inline-flex min-h-5 min-w-5 items-center justify-center rounded-full bg-clay px-1 font-mono text-caption leading-none text-paper"
        >
          {badge.label}
        </span>
      ) : null}
    </span>
  );
  const triggerClass = cn(
    "inline-flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-btn-sm",
    surface === "dark" ? "text-paper hover:bg-umber" : "text-ink hover:bg-mist",
  );

  const body = (
    <FeedBody
      items={items}
      unread={unread}
      onRead={readOne}
      onReadAll={readAll}
      onNavigate={close}
      sheet={variant === "sheet"}
    />
  );

  return (
    <>
      {variant === "popover" ? (
        <Popover open={open} onOpenChange={onOpenChange}>
          <PopoverTrigger aria-label={label} className={triggerClass}>
            {trigger}
          </PopoverTrigger>
          <PopoverContent side="right" align="end" className="w-[min(380px,calc(100vw-2rem))]">
            {body}
          </PopoverContent>
        </Popover>
      ) : (
        <Sheet open={open} onOpenChange={onOpenChange}>
          <SheetTrigger aria-label={label} className={triggerClass}>
            {trigger}
          </SheetTrigger>
          <SheetContent side="bottom" className="flex flex-col gap-4 p-6">
            <SheetTitle className="sr-only">Notifications</SheetTitle>
            {body}
          </SheetContent>
        </Sheet>
      )}
      <span role="status" aria-live="polite" className="sr-only">
        {announce}
      </span>
    </>
  );
}

function FeedBody({
  items,
  unread,
  onRead,
  onReadAll,
  onNavigate,
  sheet,
}: {
  items: InAppNotification[];
  unread: number | null;
  onRead: (item: InAppNotification) => Promise<void>;
  onReadAll: () => Promise<void>;
  onNavigate: () => void;
  sheet: boolean;
}) {
  const loaded = unread !== null;
  return (
    <div className="flex flex-col gap-3">
      <div className={cn("flex items-center justify-between gap-3", sheet && "pr-11")}>
        <p className="m-0 font-sans text-body font-semibold text-ink">Notifications</p>
        <Button variant="link" size="sm" disabled={!loaded || unread === 0} onClick={onReadAll}>
          Mark all as read
        </Button>
      </div>
      {loaded && items.length === 0 ? (
        <p className="m-0 font-sans text-body-sm text-slate">{NO_NOTIFICATIONS}</p>
      ) : null}
      {items.length > 0 ? (
        <ul className="m-0 flex max-h-[60dvh] list-none flex-col overflow-y-auto p-0">
          {items.map((item) => (
            <li key={item.id} className="border-b border-mortar last:border-b-0">
              <NotificationRow item={item} onRead={onRead} onNavigate={onNavigate} />
            </li>
          ))}
        </ul>
      ) : null}
      <div className="pt-1">
        <ButtonLink as={Link} href="/notifications" variant="ghost" size="sm" onClick={onNavigate}>
          All notifications
        </ButtonLink>
      </div>
    </div>
  );
}

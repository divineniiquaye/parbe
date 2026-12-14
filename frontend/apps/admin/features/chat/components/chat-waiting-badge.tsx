"use client";

import { useEffect, useState } from "react";

import { pollChatSummaryAction } from "../actions";
import { CHAT_SUMMARY_EVENT } from "../types";

/*
 * The clay waiting-count pill in the sidebar (design-tokens.md §8.8). It polls
 * `GET /v1/chat/summary` every 15 seconds while the tab is visible and also listens for the
 * inbox's `summary` socket frame, so the count lands before the next poll. A failed poll leaves the
 * last known number in place; a role without chat never renders the entry or this badge.
 */

const SUMMARY_POLL_MS = 15_000;

export function ChatWaitingBadge({ collapsed = false }: { collapsed?: boolean }) {
  const [waiting, setWaiting] = useState(0);

  useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;

    const load = async () => {
      const result = await pollChatSummaryAction().catch(() => null);
      if (!cancelled && result?.ok) setWaiting(Math.max(0, result.data.waiting));
    };

    const tick = () => {
      if (cancelled) return;
      void load();
      timer = setTimeout(tick, SUMMARY_POLL_MS);
    };

    const onSummary = (event: Event) => {
      const detail = (event as CustomEvent<{ waiting?: unknown }>).detail;
      if (typeof detail?.waiting === "number") setWaiting(Math.max(0, detail.waiting));
    };

    const onVisibility = () => {
      if (!document.hidden) void load();
    };

    // The first count arrives at once; later ones every 15 s while the portal is open.
    timer = setTimeout(tick, 0);
    window.addEventListener(CHAT_SUMMARY_EVENT, onSummary);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      cancelled = true;
      if (timer !== null) clearTimeout(timer);
      window.removeEventListener(CHAT_SUMMARY_EVENT, onSummary);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);

  if (waiting <= 0) return null;
  const label = waiting > 99 ? "99+" : String(waiting);

  return (
    <span
      className={
        collapsed
          ? "absolute top-1 right-1 inline-flex h-5 min-w-5 items-center justify-center rounded-full bg-clay px-1 font-mono text-caption leading-none text-paper"
          : "ml-auto inline-flex min-h-6 min-w-6 items-center justify-center rounded-full bg-clay px-1.5 font-mono text-caption uppercase text-paper"
      }
    >
      <span aria-hidden="true">{label}</span>
      <span className="sr-only"> {waiting} waiting</span>
    </span>
  );
}

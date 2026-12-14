"use client";

import { useSyncExternalStore } from "react";

const MINUTE_MS = 60_000;

/*
 * The minute the clock is in, as a number that changes once a minute. Read through useSyncExternalStore,
 * so the labels refresh on the minute without a state update inside an effect.
 */
function currentMinute(): number {
  return Math.floor(Date.now() / MINUTE_MS);
}

function subscribeToMinutes(notify: () => void): () => void {
  const timer = window.setInterval(notify, MINUTE_MS);
  return () => window.clearInterval(timer);
}

export function useNow(): Date | null {
  const minute = useSyncExternalStore(subscribeToMinutes, currentMinute, () => 0);
  return minute === 0 ? null : new Date(minute * MINUTE_MS);
}

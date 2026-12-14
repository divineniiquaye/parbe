import type { ChatMessage } from "@superhost/validation";

/*
 * Message ordering for the inbox. The socket and the 5-second poll may deliver the same message:
 * the merge de-duplicates by `seq` (the API's per-conversation order) and returns ascending `seq`,
 * so a late poll never rewinds or repeats the thread (api.md §24.3).
 */

export function mergeChatMessages(
  existing: readonly ChatMessage[],
  incoming: readonly ChatMessage[],
): ChatMessage[] {
  const bySeq = new Map<number, ChatMessage>();
  for (const message of existing) bySeq.set(message.seq, message);
  for (const message of incoming) bySeq.set(message.seq, message);
  return [...bySeq.values()].toSorted((left, right) => left.seq - right.seq || left.id - right.id);
}

export function latestSeq(messages: readonly ChatMessage[]): number {
  let latest = 0;
  for (const message of messages) {
    if (message.seq > latest) latest = message.seq;
  }
  return latest;
}

export function staffLineLabel(authorName: string | null): string {
  const first = authorName?.trim().split(/\s+/)[0] ?? "";
  return `${(first || "Staff").toUpperCase()} · EBAAR HOMES`;
}

export function chatTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return new Intl.DateTimeFormat("en-GB", {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(date);
}

export function waitTime(awaitingSince: string | null, now: Date = new Date()): string {
  if (!awaitingSince) return "";
  const started = new Date(awaitingSince).getTime();
  if (Number.isNaN(started)) return "";
  const minutes = Math.floor(Math.max(0, now.getTime() - started) / 60_000);
  if (minutes < 1) return "0M";
  if (minutes < 60) return `${minutes}M`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) {
    const rest = minutes % 60;
    return rest === 0 ? `${hours}H` : `${hours}H ${rest}M`;
  }
  const days = Math.floor(hours / 24);
  const rest = hours % 24;
  return rest === 0 ? `${days}D` : `${days}D ${rest}H`;
}

export function chatNow(): Date {
  return new Date();
}

export function conversationName(
  contactName: string | null | undefined,
  guestName: string | null | undefined,
): string {
  return contactName?.trim() || guestName?.trim() || "Visitor";
}

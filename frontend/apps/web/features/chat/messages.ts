import type { ChatMessage } from "@superhost/validation";

/*
 * Message ordering for the widget. The socket and the 5-second poll may deliver the same message:
 * the merge de-duplicates by `seq` (the API's per-conversation order) and returns ascending `seq`,
 * so a late poll never rewinds or repeats the log.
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

export function hasFreeTextVisitorMessage(messages: readonly ChatMessage[]): boolean {
  return messages.some((message, index) => {
    if (message.authorKind !== "visitor") return false;
    const next = messages[index + 1];
    return !(next?.authorKind === "bot" && next.botAnswerId !== null);
  });
}

export function arrivalReadSeq(
  arrivals: readonly ChatMessage[],
  view: { hidden: boolean; inView: boolean },
): number | null {
  if (view.hidden || !view.inView) return null;
  let answered = false;
  let highest = 0;
  for (const message of arrivals) {
    if (message.authorKind === "staff" || message.authorKind === "bot") answered = true;
    if (message.seq > highest) highest = message.seq;
  }
  return answered && highest > 0 ? highest : null;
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

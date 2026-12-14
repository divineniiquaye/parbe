import type { ChatMessage } from "@superhost/validation";

/*
 * Automatic replies fold (design-tokens.md §8.6). The log is shown as items: a quick question and
 * its bot answer are one automatic item (paired by `botAnswerId` and the visitor message just
 * before it); the greeting and the acknowledgement are automatic items too. Staff, visitor and
 * system lines are never folded. Pure, so the rules are unit-tested without a browser.
 */

export type ChatFoldKind = "auto" | "visitor" | "staff" | "system";

export interface ChatFoldItem {
  seq: number;
  kind: ChatFoldKind;
  open: boolean;
  header: string | null;
  messages: ChatMessage[];
  body: string | null;
}

const GREETING_HEADER = "AUTOMATIC REPLY · Welcome";
const ACKNOWLEDGEMENT_HEADER = "AUTOMATIC REPLY · Message received";
const ANSWER_HEADER = "AUTOMATIC REPLY";

type AutoVariant = "greeting" | "quick" | "lone" | "acknowledgement";

function isQuickAnswerTo(
  question: ChatMessage,
  answer: ChatMessage | undefined,
): answer is ChatMessage {
  return (
    answer !== undefined &&
    answer.authorKind === "bot" &&
    answer.botAnswerId !== null &&
    answer.seq === question.seq + 1
  );
}

export function foldChatItems(messages: readonly ChatMessage[], greeting: string): ChatFoldItem[] {
  const drafts: Array<{ item: ChatFoldItem; variant: AutoVariant | null }> = [];
  if (greeting) {
    drafts.push({
      variant: "greeting",
      item: {
        seq: 0,
        kind: "auto",
        open: false,
        header: GREETING_HEADER,
        messages: [],
        body: greeting,
      },
    });
  }

  for (let index = 0; index < messages.length; index += 1) {
    const current = messages[index];
    if (!current) continue;
    const next = messages[index + 1];

    if (current.authorKind === "visitor" && isQuickAnswerTo(current, next)) {
      drafts.push({
        variant: "quick",
        item: {
          seq: current.seq,
          kind: "auto",
          open: false,
          header: `AUTOMATIC REPLY · ${current.body}`,
          messages: [current, next],
          body: next.body,
        },
      });
      index += 1;
      continue;
    }

    if (current.authorKind === "bot") {
      const acknowledgement = current.botAnswerId === null;
      drafts.push({
        variant: acknowledgement ? "acknowledgement" : "lone",
        item: {
          seq: current.seq,
          kind: "auto",
          open: false,
          header: acknowledgement ? ACKNOWLEDGEMENT_HEADER : ANSWER_HEADER,
          messages: [current],
          body: current.body,
        },
      });
      continue;
    }

    const last = drafts.at(-1)?.item;
    if (
      last &&
      last.kind === current.authorKind &&
      last.messages[0]?.authorName === current.authorName
    ) {
      last.messages.push(current);
      continue;
    }
    drafts.push({
      variant: null,
      item: {
        seq: current.seq,
        kind: current.authorKind,
        open: true,
        header: null,
        messages: [current],
        body: null,
      },
    });
  }

  // Open rules: the greeting while nothing was sent; an acknowledgement while nothing newer exists;
  // a quick answer only when it is the newest automatic item.
  const lastAutomatic = drafts.findLastIndex((draft) => draft.item.kind === "auto");
  return drafts.map((draft, index) => {
    const { item, variant } = draft;
    if (item.kind !== "auto") return item;
    let open: boolean;
    if (variant === "greeting") open = messages.length === 0;
    else if (variant === "acknowledgement") open = index === drafts.length - 1;
    else open = index === lastAutomatic;
    return Object.assign(item, { open });
  });
}

export function chatItemForSeq(items: readonly ChatFoldItem[], seq: number): ChatFoldItem | null {
  return items.find((item) => item.seq === seq || item.messages.some((m) => m.seq === seq)) ?? null;
}

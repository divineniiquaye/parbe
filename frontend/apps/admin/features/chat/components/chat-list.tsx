import Link from "next/link";

import { ButtonLink, cn, EmptyState, MonoLabel, StatusPill } from "@superhost/ui";
import type { ChatSummary, StaffChatConversation } from "@superhost/validation";

import { chatNow, chatTime, conversationName, waitTime } from "../messages";
import { CHAT_TABS, type ChatTab } from "../types";

/*
 * The inbox list (design-tokens.md §8.8): Waiting/Open/Closed tabs, then rows with the contact name
 * (or Visitor), a one-line preview, the mono last time, a WAITING pill with the wait time and the
 * guest restriction pill. It is a server component: the tabs are links, so the page server-renders
 * the chosen page and the browser never calls the API.
 */

interface ChatListProps {
  status: ChatTab;
  summary: ChatSummary;
  conversations: readonly StaffChatConversation[];
  nextCursor: string | null;
  selectedId?: string;
}

const TAB_LABEL: Record<ChatTab, string> = {
  waiting: "Waiting",
  open: "Open",
  closed: "Closed",
};

function href(status: ChatTab, cursor?: string | null): string {
  const params = new URLSearchParams({ status });
  if (cursor) params.set("cursor", cursor);
  return `/messages?${params.toString()}`;
}

function tabClass(active: boolean): string {
  return cn(
    "inline-flex min-h-11 items-center rounded-pill px-3 font-sans text-body-sm font-medium transition-colors duration-fast ease-out-quart motion-reduce:transition-none",
    "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay",
    active ? "bg-ink text-paper" : "text-slate hover:bg-paper hover:text-ink",
  );
}

const EMPTY: Record<ChatTab, { label: string; sentence: string }> = {
  waiting: {
    label: "No one is waiting",
    sentence: "When a visitor asks for a person, the conversation moves to the top of this list.",
  },
  open: {
    label: "No open conversations",
    sentence: "Conversations with the website chat will appear here.",
  },
  closed: {
    label: "No closed conversations",
    sentence: "Conversations you close stay here for reference.",
  },
};

function ConversationRow({
  conversation,
  status,
  selected,
  now,
}: {
  conversation: StaffChatConversation;
  status: ChatTab;
  selected: boolean;
  now: Date;
}) {
  const name = conversationName(conversation.contact?.name, conversation.guest?.name);
  const waiting = conversation.status === "open" && conversation.awaitingSince !== null;
  return (
    <li>
      <Link
        href={`/messages/chat/${conversation.id}?status=${status}`}
        aria-current={selected ? "page" : undefined}
        className={cn(
          "flex min-h-11 flex-col gap-1 rounded-card-sm px-3 py-3 no-underline transition-colors duration-fast ease-out-quart motion-reduce:transition-none",
          "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay",
          selected ? "bg-mist" : "hover:bg-mist",
        )}
      >
        <span className="flex items-baseline justify-between gap-2">
          <span className="min-w-0 truncate font-sans text-body-sm font-medium text-ink">
            {name}
          </span>
          <time
            dateTime={conversation.lastMessageAt}
            className="shrink-0 font-mono text-caption text-slate"
          >
            {chatTime(conversation.lastMessageAt)}
          </time>
        </span>
        <span className="line-clamp-1 font-sans text-body-sm text-slate">
          {conversation.preview?.trim() || "No messages yet."}
        </span>
        {waiting || conversation.guestRestriction ? (
          <span className="mt-1 flex flex-wrap items-center gap-2">
            {waiting ? (
              <StatusPill
                domain="chat.conversation"
                status="waiting"
                detail={waitTime(conversation.awaitingSince, now)}
              />
            ) : null}
            {conversation.guestRestriction ? (
              <StatusPill domain="guest.restriction" status={conversation.guestRestriction} />
            ) : null}
          </span>
        ) : null}
      </Link>
    </li>
  );
}

export function ChatList({
  status,
  summary,
  conversations,
  nextCursor,
  selectedId,
}: ChatListProps) {
  const now = chatNow();
  const empty = EMPTY[status];

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="border-b border-mortar px-3 py-3">
        <nav aria-label="Conversation views">
          <ul className="m-0 flex list-none gap-1 overflow-x-auto rounded-pill bg-mist p-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
            {CHAT_TABS.map((tab) => {
              const active = tab === status;
              return (
                <li key={tab} className="shrink-0">
                  <Link
                    href={href(tab)}
                    aria-current={active ? "page" : undefined}
                    className={cn(tabClass(active), "whitespace-nowrap")}
                  >
                    {TAB_LABEL[tab]}
                    {tab === "waiting" ? ` (${summary.waiting})` : null}
                    {tab === "open" ? ` (${summary.open})` : null}
                  </Link>
                </li>
              );
            })}
          </ul>
        </nav>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-2 py-2">
        {conversations.length === 0 ? (
          <EmptyState label={empty.label} action={null} className="m-2">
            {empty.sentence}
          </EmptyState>
        ) : (
          <>
            <MonoLabel className="block px-3 pb-2">
              {conversations.length}
              {nextCursor ? "+" : ""}{" "}
              {conversations.length === 1 ? "conversation" : "conversations"}
            </MonoLabel>
            <ul className="m-0 flex list-none flex-col gap-1 p-0">
              {conversations.map((conversation) => (
                <ConversationRow
                  key={conversation.id}
                  conversation={conversation}
                  status={status}
                  selected={conversation.id === selectedId}
                  now={now}
                />
              ))}
            </ul>
            {nextCursor ? (
              <div className="p-3">
                <ButtonLink as={Link} href={href(status, nextCursor)} variant="ghost" size="sm">
                  More conversations
                </ButtonLink>
              </div>
            ) : null}
          </>
        )}
      </div>
    </div>
  );
}

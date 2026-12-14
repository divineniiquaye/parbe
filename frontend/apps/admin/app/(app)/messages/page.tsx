import type { Metadata } from "next";
import Link from "next/link";

import { ChatList, ChatWorkspace, parseChatTab } from "@/features/chat";
import { getChatSummary, listChatConversations } from "@/features/chat/server";
import {
  canOpenInbox,
  listMessages,
  MessagesBoard,
  messagesHref,
  type MessagesTab,
  MessagesTabs,
  parseMessagesTab,
} from "@/features/messages";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { getOrgContext } from "@/lib/org";
import { ButtonLink, EmptyState, MonoLabel } from "@superhost/ui";
import {
  type ChatCannedReply,
  type ChatMessage,
  type ContactMessageStatus,
  contactMessageStatusValues,
} from "@superhost/validation";

export const metadata: Metadata = { title: "Messages" };

// Constant elements and values: react-perf flags JSX and arrays built inside the render.
const SETTINGS = (
  <ButtonLink as={Link} href="/messages/settings" variant="ghost" size="sm">
    Settings
  </ButtonLink>
);
const TAB_HREFS: Record<MessagesTab, string> = {
  chats: messagesHref("chats"),
  contact: messagesHref("contact"),
};
const NO_MESSAGES: ChatMessage[] = [];
const NO_CANNED_REPLIES: ChatCannedReply[] = [];

const FILTERS: { label: string; value: ContactMessageStatus | null }[] = [
  { label: "All", value: null },
  { label: "New", value: "new" },
  { label: "Read", value: "read" },
  { label: "Closed", value: "closed" },
];

function parseStatus(raw: string | string[] | undefined): ContactMessageStatus | undefined {
  const value = Array.isArray(raw) ? raw[0] : raw;
  return contactMessageStatusValues.find((status) => status === value);
}

export default async function MessagesPage({
  searchParams,
}: {
  searchParams: Promise<{
    tab?: string | string[];
    status?: string | string[];
    cursor?: string | string[];
  }>;
}) {
  const context = await getOrgContext();
  if (!canOpenInbox(context.role)) {
    return (
      <>
        <PageHeader title="Messages" />
        <ForbiddenState what="messages" />
      </>
    );
  }

  const raw = await searchParams;
  const tab = parseMessagesTab(raw.tab);
  const summary = await getChatSummary();

  if (tab === "contact") {
    const status = parseStatus(raw.status);
    const page = await listMessages(status);
    const count = page.data.length;

    return (
      <>
        <PageHeader title="Messages" />
        <MessagesTabs value="contact" hrefs={TAB_HREFS} waiting={summary.waiting} />
        <div className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <nav aria-label="Filter messages" className="flex flex-wrap gap-2">
              {FILTERS.map((filter) => {
                const active =
                  status === (filter.value ?? undefined) || (!status && filter.value === null);
                return (
                  <Link
                    key={filter.label}
                    href={messagesHref("contact", filter.value ?? undefined)}
                    aria-current={active ? "page" : undefined}
                    className={
                      active
                        ? "inline-flex min-h-11 items-center rounded-pill bg-ink px-4 font-sans text-body-sm font-medium text-paper"
                        : "inline-flex min-h-11 items-center rounded-pill border-[1.5px] border-taupe px-4 font-sans text-body-sm font-medium text-ink hover:bg-mist"
                    }
                  >
                    {filter.label}
                  </Link>
                );
              })}
            </nav>
            <MonoLabel>
              {count} {count === 1 ? "message" : "messages"}
            </MonoLabel>
          </div>

          {page.data.length === 0 ? (
            <EmptyState
              label={status ? `NO ${status.toUpperCase()} MESSAGES` : "NO MESSAGES"}
              action={null}
            >
              {status
                ? "Nothing in this view. Try another filter."
                : "Messages sent from the website contact page will appear here."}
            </EmptyState>
          ) : (
            <MessagesBoard messages={page.data} />
          )}
        </div>
      </>
    );
  }

  const status = parseChatTab(raw.status);
  const cursor = Array.isArray(raw.cursor) ? raw.cursor[0] : raw.cursor;
  const page = await listChatConversations({ status, cursor: cursor || undefined, limit: 50 });

  return (
    <>
      <PageHeader title="Messages" actions={SETTINGS} />
      <MessagesTabs value="chats" hrefs={TAB_HREFS} waiting={summary.waiting} />
      <ChatWorkspace
        role={context.role}
        status={status}
        summary={summary}
        conversation={null}
        messages={NO_MESSAGES}
        cannedReplies={NO_CANNED_REPLIES}
      >
        <ChatList
          status={status}
          summary={summary}
          conversations={page.data}
          nextCursor={page.nextCursor}
        />
      </ChatWorkspace>
    </>
  );
}

import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { ChatList, ChatWorkspace, parseChatTab } from "@/features/chat";
import {
  getChatConversation,
  getChatSummary,
  listCannedReplies,
  listChatConversations,
} from "@/features/chat/server";
import { canOpenInbox, messagesHref, type MessagesTab, MessagesTabs } from "@/features/messages";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { ApiError } from "@/lib/api";
import { getOrgContext } from "@/lib/org";
import { ButtonLink } from "@superhost/ui";
import { uuid } from "@superhost/validation";

export const metadata: Metadata = { title: "Messages" };

// Constant elements and values: react-perf flags JSX and objects built inside the render.
const SETTINGS = (
  <ButtonLink as={Link} href="/messages/settings" variant="ghost" size="sm">
    Settings
  </ButtonLink>
);
const TAB_HREFS: Record<MessagesTab, string> = {
  chats: messagesHref("chats"),
  contact: messagesHref("contact"),
};

export default async function MessagesConversationPage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: Promise<{ status?: string | string[] }>;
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

  const { id } = await params;
  if (!uuid.safeParse(id).success) notFound();
  const status = parseChatTab((await searchParams).status);

  const [summary, page, cannedReplies, detail] = await Promise.all([
    getChatSummary(),
    listChatConversations({ status, limit: 50 }),
    listCannedReplies(),
    getChatConversation(id, { limit: 100 }).catch((error: unknown) => {
      if (error instanceof ApiError && error.status === 404) return null;
      throw error;
    }),
  ]);
  if (!detail) notFound();

  return (
    <>
      <PageHeader title="Messages" actions={SETTINGS} />
      <MessagesTabs value="chats" hrefs={TAB_HREFS} waiting={summary.waiting} />
      <ChatWorkspace
        key={detail.conversation.id}
        role={context.role}
        status={status}
        summary={summary}
        conversation={detail.conversation}
        messages={detail.messages}
        cannedReplies={cannedReplies}
      >
        <ChatList
          status={status}
          summary={summary}
          conversations={page.data}
          nextCursor={page.nextCursor}
          selectedId={detail.conversation.id}
        />
      </ChatWorkspace>
    </>
  );
}

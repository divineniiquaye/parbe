import "server-only";
import { orgApi } from "@/lib/org";
import type {
  ChatBotAnswer,
  ChatCannedReply,
  ChatDetailQueryValues,
  ChatListQueryValues,
  ChatSummary,
  Page,
  StaffChatConversation,
  StaffChatDetail,
} from "@superhost/validation";

/*
 * The staff chat reads (api.md §23.3), server-only. The admin never calls the Rust API from the
 * browser; every page, poll and server action goes through `orgApi`, which sends the JWT and the
 * active org. The API enforces O/A/M/S on every call.
 */

export function getChatSummary(): Promise<ChatSummary> {
  return orgApi<ChatSummary>("/v1/chat/summary");
}

export function listChatConversations(
  query: ChatListQueryValues = {},
): Promise<Page<StaffChatConversation>> {
  return orgApi<Page<StaffChatConversation>>("/v1/chat/conversations", {
    query: {
      status: query.status,
      q: query.q,
      cursor: query.cursor,
      limit: query.limit,
    },
  });
}

export function getChatConversation(
  id: string,
  query: ChatDetailQueryValues = {},
): Promise<StaffChatDetail> {
  return orgApi<StaffChatDetail>(`/v1/chat/conversations/${encodeURIComponent(id)}`, {
    query: { afterSeq: query.afterSeq, limit: query.limit },
  });
}

export async function listBotAnswers(): Promise<ChatBotAnswer[]> {
  const page = await orgApi<Page<ChatBotAnswer>>("/v1/chat/bot-answers");
  return page.data;
}

export async function listCannedReplies(): Promise<ChatCannedReply[]> {
  const page = await orgApi<Page<ChatCannedReply>>("/v1/chat/canned-replies");
  return page.data;
}

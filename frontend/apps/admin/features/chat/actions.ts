"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { getOrgContext, orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { canSeeChat } from "@/lib/roles";
import {
  type ChatBotAnswer,
  chatBotAnswerInput,
  type ChatCannedReply,
  chatCannedReplyInput,
  chatDetailQueryInput,
  chatStaffMessageCallInput,
  type ChatSummary,
  type ChatTicket,
  type StaffChatConversation,
  type StaffChatDetail,
  type StaffChatMessageWrite,
  uuid,
} from "@superhost/validation";

import { type MoveDirection, movePair, type PositionedItem } from "./catalogue";
import { describeChatError } from "./errors";
import { listBotAnswers, listCannedReplies } from "./server";

/*
 * Staff chat mutations (api.md §23.3) and the two polling reads. Every action re-checks the role
 * before calling the API (the API refuses again), returns `{ ok, data | error }`, and maps the
 * chat's own 422 rules to their exact sentences. The socket is opened only with the short-lived
 * ticket from `requestChatTicketAction`; no ticket or API address ever reaches the browser URL.
 */

const NO_ROLE = "Your role cannot use chat.";

async function denyChat(): Promise<ActionResult<never> | null> {
  const context = await getOrgContext();
  return canSeeChat(context.role) ? null : failure(NO_ROLE);
}

function chatFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  const rule = typeof error.details?.rule === "string" ? error.details.rule : undefined;
  return failure(
    describeChatError({
      status: error.status,
      code: error.code,
      rule,
      message: error.message,
    }),
  );
}

function invalidConversation(): ActionResult<never> {
  return failure("That conversation does not exist.");
}

export async function pollChatSummaryAction(): Promise<ActionResult<ChatSummary>> {
  const denied = await denyChat();
  if (denied) return denied;
  try {
    return { ok: true, data: await orgApi<ChatSummary>("/v1/chat/summary") };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function requestChatTicketAction(): Promise<ActionResult<ChatTicket>> {
  const denied = await denyChat();
  if (denied) return denied;
  try {
    return {
      ok: true,
      data: await orgApi<ChatTicket>("/v1/chat/ticket", { method: "POST", body: {} }),
    };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function pollChatConversationAction(
  conversationId: string,
  afterSeq: number,
): Promise<ActionResult<StaffChatDetail>> {
  const denied = await denyChat();
  if (denied) return denied;
  const parsed = chatDetailQueryInput.safeParse({ afterSeq });
  if (!parsed.success) return failure("That conversation does not exist.");
  if (!isUuid(conversationId)) return invalidConversation();
  try {
    return {
      ok: true,
      data: await orgApi<StaffChatDetail>(
        `/v1/chat/conversations/${encodeURIComponent(conversationId)}`,
        { query: { afterSeq: parsed.data.afterSeq } },
      ),
    };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function sendChatMessageAction(input: {
  conversationId: string;
  clientId: string;
  body: string;
}): Promise<ActionResult<StaffChatMessageWrite>> {
  const denied = await denyChat();
  if (denied) return denied;
  const parsed = chatStaffMessageCallInput.safeParse(input);
  if (!parsed.success) return invalidInput(parsed.error);
  const { conversationId, clientId, body } = parsed.data;
  try {
    const data = await orgApi<StaffChatMessageWrite>(
      `/v1/chat/conversations/${encodeURIComponent(conversationId)}/messages`,
      { method: "POST", body: { clientId, body } },
    );
    revalidatePath("/chat");
    revalidatePath("/messages");
    return { ok: true, data };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function closeChatConversationAction(
  conversationId: string,
): Promise<ActionResult<StaffChatConversation>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(conversationId)) return invalidConversation();
  try {
    const data = await orgApi<StaffChatConversation>(
      `/v1/chat/conversations/${encodeURIComponent(conversationId)}/close`,
      { method: "POST", body: {} },
    );
    revalidatePath("/chat");
    revalidatePath("/messages");
    revalidatePath(`/chat/${conversationId}`);
    revalidatePath(`/messages/chat/${conversationId}`);
    return { ok: true, data };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function reopenChatConversationAction(
  conversationId: string,
): Promise<ActionResult<StaffChatConversation>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(conversationId)) return invalidConversation();
  try {
    const data = await orgApi<StaffChatConversation>(
      `/v1/chat/conversations/${encodeURIComponent(conversationId)}/reopen`,
      { method: "POST", body: {} },
    );
    revalidatePath("/chat");
    revalidatePath("/messages");
    revalidatePath(`/chat/${conversationId}`);
    revalidatePath(`/messages/chat/${conversationId}`);
    return { ok: true, data };
  } catch (error) {
    return chatFailure(error);
  }
}

// ---------------------------------------------------------------------------------------------
// Catalogue: bot answers and canned replies (design-tokens.md §8.8, api.md §23.3)
// ---------------------------------------------------------------------------------------------

function isUuid(value: string): boolean {
  return uuid.safeParse(value).success;
}

function invalidCatalogueItem(): ActionResult<never> {
  return failure("That item does not exist.");
}

export async function createBotAnswerAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  const parsed = chatBotAnswerInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const created = await orgApi<ChatBotAnswer>("/v1/chat/bot-answers", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id: created.id } };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function updateBotAnswerAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id)) return invalidCatalogueItem();
  const parsed = chatBotAnswerInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    await orgApi<ChatBotAnswer>(`/v1/chat/bot-answers/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id } };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function toggleBotAnswerAction(
  id: string,
  active: boolean,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id)) return invalidCatalogueItem();
  try {
    await orgApi<ChatBotAnswer>(`/v1/chat/bot-answers/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: { active },
    });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id } };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function moveBotAnswerAction(
  id: string,
  direction: MoveDirection,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id) || (direction !== "up" && direction !== "down")) {
    return invalidCatalogueItem();
  }
  try {
    const items = await listBotAnswers();
    return await applyMove("/v1/chat/bot-answers", items, id, direction);
  } catch (error) {
    return chatFailure(error);
  }
}

export async function deleteBotAnswerAction(id: string): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id)) return invalidCatalogueItem();
  try {
    await orgApi<void>(`/v1/chat/bot-answers/${encodeURIComponent(id)}`, { method: "DELETE" });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id } };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function createCannedReplyAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  const parsed = chatCannedReplyInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const created = await orgApi<ChatCannedReply>("/v1/chat/canned-replies", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id: created.id } };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function updateCannedReplyAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id)) return invalidCatalogueItem();
  const parsed = chatCannedReplyInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    await orgApi<ChatCannedReply>(`/v1/chat/canned-replies/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id } };
  } catch (error) {
    return chatFailure(error);
  }
}

export async function moveCannedReplyAction(
  id: string,
  direction: MoveDirection,
): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id) || (direction !== "up" && direction !== "down")) {
    return invalidCatalogueItem();
  }
  try {
    const items = await listCannedReplies();
    return await applyMove("/v1/chat/canned-replies", items, id, direction);
  } catch (error) {
    return chatFailure(error);
  }
}

export async function deleteCannedReplyAction(id: string): Promise<ActionResult<{ id: string }>> {
  const denied = await denyChat();
  if (denied) return denied;
  if (!isUuid(id)) return invalidCatalogueItem();
  try {
    await orgApi<void>(`/v1/chat/canned-replies/${encodeURIComponent(id)}`, { method: "DELETE" });
    revalidatePath("/chat/settings");
    revalidatePath("/messages/settings");
    return { ok: true, data: { id } };
  } catch (error) {
    return chatFailure(error);
  }
}

async function applyMove(
  path: string,
  items: readonly PositionedItem[],
  id: string,
  direction: MoveDirection,
): Promise<ActionResult<{ id: string }>> {
  const index = items.findIndex((item) => item.id === id);
  if (index < 0) return invalidCatalogueItem();
  const changes = movePair(items, index, direction);
  const [current, neighbour] = changes ?? [];
  if (!current || !neighbour) return { ok: true, data: { id } };
  // Two swaps: writing both positions in order keeps the dense order without an extra endpoint.
  await orgApi(path + `/${encodeURIComponent(current.id)}`, {
    method: "PATCH",
    body: { position: current.position },
  });
  await orgApi(path + `/${encodeURIComponent(neighbour.id)}`, {
    method: "PATCH",
    body: { position: neighbour.position },
  });
  revalidatePath("/chat/settings");
  revalidatePath("/messages/settings");
  return { ok: true, data: { id } };
}

"use server";

import { randomBytes } from "node:crypto";

import { cookies, headers } from "next/headers";

import {
  chatContactInput,
  chatContactNameInput,
  type ChatContactNameValues,
  type ChatContactValues,
  type ChatConversationEnvelope,
  type ChatConversationWrite,
  chatMessageInput,
  type ChatMessageValues,
  chatQuickReplyCallInput,
  type ChatQuickReplyCallValues,
  chatReadInput,
  type ChatReadValues,
  type ChatSession,
  chatSessionInput,
  type ChatSessionValues,
  type ChatTicket,
} from "@superhost/validation";

import { ApiError, type ChatVisitor, chatVisitorApi, type RequestOptions } from "../../lib/api";
import { auth } from "../../lib/auth";
import { appEnv, webServiceToken } from "../../lib/env";
import { chatClientHash, clientIpFromHeaders, utcDate } from "./client-hash";
import type { ChatActionFailure, ChatActionResult } from "./types";
import {
  CHAT_COOKIE,
  clearVisitorCookie,
  ensureVisitorToken,
  isVisitorToken,
  visitorCookieOptions,
} from "./visitor";

/*
 * The website's chat HTTP (api.md §23.2), server-only. Every call carries the server-side
 * `X-Web-Service-Token`, the httpOnly `eb_chat` cookie as `X-Chat-Visitor`, the salted client hash
 * and, when signed in, the guest JWT. The browser never sees the API URL or token; it receives
 * `{ ok, data | error }` from these actions (AGENTS.md §2.8).
 */

const MIN_SERVICE_TOKEN_LENGTH = 32;
const NOT_CONFIGURED: ChatActionFailure = {
  code: "chat_not_configured",
  message: "Chat is unavailable right now.",
};
const NO_VISITOR: ChatActionFailure = {
  code: "chat_session_ended",
  message: "Open the chat again to continue.",
};
const NETWORK: ChatActionFailure = {
  code: "network",
  message: "Check your connection and try again.",
};

function invalidInput(message: string, fields?: Record<string, string>): ChatActionFailure {
  return { code: "invalid_input", message, ...(fields ? { fields } : {}) };
}

function fieldMap(details: Record<string, unknown>): Record<string, string> | undefined {
  const raw = details.fields;
  if (raw === null || typeof raw !== "object" || Array.isArray(raw)) return undefined;
  const fields: Record<string, string> = {};
  for (const [key, value] of Object.entries(raw)) {
    if (typeof value === "string" && value.length > 0) fields[key] = value;
  }
  return Object.keys(fields).length > 0 ? fields : undefined;
}

function fromApiError(error: unknown): ChatActionFailure {
  if (error instanceof ApiError) {
    const retry = error.details.retryAfterSeconds;
    const fields = fieldMap(error.details);
    return {
      code: error.code,
      message: error.message || "Something went wrong. Try again.",
      ...(typeof retry === "number" && retry > 0 ? { retryAfterSeconds: retry } : {}),
      ...(fields ? { fields } : {}),
    };
  }
  return NETWORK;
}

interface GuestIdentity {
  token: string | null;
  name: string;
  email: string;
}

async function guestIdentity(): Promise<GuestIdentity> {
  try {
    const requestHeaders = await headers();
    const [token, session] = await Promise.all([
      auth.api.getToken({ headers: requestHeaders }).catch(() => null),
      auth.api.getSession({ headers: requestHeaders }).catch(() => null),
    ]);
    return {
      token: token?.token ?? null,
      name: session?.user.name ?? "",
      email: session?.user.email ?? "",
    };
  } catch {
    return { token: null, name: "", email: "" };
  }
}

interface VisitorContext {
  visitor: ChatVisitor;
  guest: GuestIdentity;
}

async function visitorContext(
  createCookie: boolean,
): Promise<{ ok: true; context: VisitorContext } | { ok: false; error: ChatActionFailure }> {
  if (webServiceToken.length < MIN_SERVICE_TOKEN_LENGTH) {
    return { ok: false, error: NOT_CONFIGURED };
  }
  const store = await cookies();
  const current = store.get(CHAT_COOKIE)?.value;
  let token: string | undefined = current;
  if (createCookie) {
    token = ensureVisitorToken(current, () => randomBytes(32).toString("base64url"));
    if (token !== current) store.set(CHAT_COOKIE, token, visitorCookieOptions(appEnv));
  }
  if (!isVisitorToken(token)) return { ok: false, error: NO_VISITOR };

  const requestHeaders = await headers();
  const clientHash = chatClientHash(
    webServiceToken,
    utcDate(new Date()),
    clientIpFromHeaders(requestHeaders),
  );
  const guest = await guestIdentity();
  return {
    ok: true,
    context: {
      visitor: {
        visitor: token,
        clientHash,
        ...(guest.token ? { token: guest.token } : {}),
      },
      guest,
    },
  };
}

async function visitorCall<T>(
  path: string,
  options: RequestOptions,
  createCookie: boolean,
): Promise<ChatActionResult<T>> {
  const resolved = await visitorContext(createCookie);
  if (!resolved.ok) return { ok: false, error: resolved.error };
  const { visitor } = resolved.context;

  try {
    const data = await chatVisitorApi<T>(path, options, visitor);
    return { ok: true, data };
  } catch (error) {
    if (error instanceof ApiError && error.status === 401 && visitor.token) {
      try {
        const data = await chatVisitorApi<T>(path, options, { ...visitor, token: undefined });
        return { ok: true, data };
      } catch (retryError) {
        return { ok: false, error: fromApiError(retryError) };
      }
    }
    return { ok: false, error: fromApiError(error) };
  }
}

export async function startChatSession(
  input: ChatSessionValues,
): Promise<ChatActionResult<ChatSession>> {
  const parsed = chatSessionInput.safeParse(input);
  if (!parsed.success) {
    return {
      ok: false,
      error: invalidInput(parsed.error.issues[0]?.message ?? "Check the page."),
    };
  }
  return visitorCall<ChatSession>(
    "/v1/chat/visitor/session",
    { method: "POST", body: parsed.data },
    true,
  );
}

export async function pollChatConversation(input: {
  afterSeq: number;
}): Promise<ChatActionResult<ChatConversationEnvelope>> {
  const parsed = chatReadInput.safeParse({ seq: input.afterSeq });
  if (!parsed.success) return { ok: false, error: invalidInput("Check the message order.") };
  return visitorCall<ChatConversationEnvelope>(
    "/v1/chat/visitor/conversation",
    { query: { afterSeq: parsed.data.seq } },
    false,
  );
}

export async function sendChatMessage(
  input: ChatMessageValues,
): Promise<ChatActionResult<ChatConversationWrite>> {
  const parsed = chatMessageInput.safeParse(input);
  if (!parsed.success) {
    return {
      ok: false,
      error: invalidInput(parsed.error.issues[0]?.message ?? "Write a message."),
    };
  }
  return visitorCall<ChatConversationWrite>(
    "/v1/chat/visitor/messages",
    { method: "POST", body: parsed.data },
    false,
  );
}

export async function sendChatQuickReply(
  input: ChatQuickReplyCallValues,
): Promise<ChatActionResult<ChatConversationWrite>> {
  const parsed = chatQuickReplyCallInput.safeParse(input);
  if (!parsed.success) return { ok: false, error: invalidInput("Choose a question again.") };
  return visitorCall<ChatConversationWrite>(
    `/v1/chat/visitor/quick-replies/${encodeURIComponent(parsed.data.botAnswerId)}`,
    { method: "POST", body: { clientId: parsed.data.clientId, page: parsed.data.page } },
    false,
  );
}

export async function sendChatContact(
  input: Partial<ChatContactValues>,
): Promise<ChatActionResult<ChatConversationWrite>> {
  const resolved = await visitorContext(false);
  if (!resolved.ok) return { ok: false, error: resolved.error };

  let body: ChatContactNameValues | ChatContactValues;
  if (resolved.context.guest.token) {
    const fallback = resolved.context.guest.email.split("@")[0] ?? "";
    const parsed = chatContactNameInput.safeParse({
      name: resolved.context.guest.name.trim() || fallback || "Guest",
    });
    if (!parsed.success) return { ok: false, error: invalidInput("Enter your name.") };
    body = parsed.data;
  } else {
    const parsed = chatContactInput.safeParse({
      name: input.name ?? "",
      email: input.email?.trim() ? input.email : undefined,
      phone: input.phone?.trim() ? input.phone : undefined,
    });
    if (!parsed.success) {
      const fields: Record<string, string> = {};
      for (const issue of parsed.error.issues) {
        const key = issue.path[0];
        if (typeof key === "string" && fields[key] === undefined) fields[key] = issue.message;
      }
      return {
        ok: false,
        error: invalidInput(
          parsed.error.issues[0]?.message ?? "Check the details and try again.",
          Object.keys(fields).length > 0 ? fields : undefined,
        ),
      };
    }
    body = parsed.data;
  }

  try {
    const data = await chatVisitorApi<ChatConversationWrite>(
      "/v1/chat/visitor/contact",
      { method: "POST", body },
      resolved.context.visitor,
    );
    return { ok: true, data };
  } catch (error) {
    return { ok: false, error: fromApiError(error) };
  }
}

export async function markChatRead(
  input: ChatReadValues,
): Promise<ChatActionResult<{ seq: number }>> {
  const parsed = chatReadInput.safeParse(input);
  if (!parsed.success) return { ok: false, error: invalidInput("Check the message order.") };
  const result = await visitorCall<undefined>(
    "/v1/chat/visitor/read",
    { method: "POST", body: parsed.data },
    false,
  );
  if (!result.ok) return result;
  return { ok: true, data: { seq: parsed.data.seq } };
}

export async function requestChatTicket(): Promise<ChatActionResult<ChatTicket>> {
  return visitorCall<ChatTicket>("/v1/chat/visitor/ticket", { method: "POST", body: {} }, false);
}

export async function endChatSession(): Promise<void> {
  const store = await cookies();
  clearVisitorCookie(store);
}

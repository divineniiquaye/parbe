import type { ChatMessage, VisitorChatContact, VisitorConversation } from "@superhost/validation";

export interface ChatActionFailure {
  code: string;
  message: string;
  retryAfterSeconds?: number;
  fields?: Record<string, string>;
}

export type ChatActionResult<T> = { ok: true; data: T } | { ok: false; error: ChatActionFailure };

export type ChatConnectionMode = "connecting" | "live" | "polling";

export interface ChatConversationEvent {
  id: string;
  status: VisitorConversation["status"];
  contact: VisitorChatContact | null;
  waiting: boolean;
  lastSeq: number;
}

export type ChatServerFrame =
  | {
      type: "ready";
      role: "visitor" | "staff";
      heartbeatSeconds: number;
      maxLifetimeSeconds: number;
    }
  | { type: "message"; conversationId: string; message: ChatMessage }
  | { type: "conversation"; conversation: ChatConversationEvent }
  | { type: "summary"; waiting: number; open: number }
  | { type: "pong" }
  | { type: "error"; code: string; message: string };

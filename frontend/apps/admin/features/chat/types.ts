import type { ChatMessage, StaffChatConversation } from "@superhost/validation";

export type ChatConnectionMode = "connecting" | "live" | "polling";

export const CHAT_TABS = ["waiting", "open", "closed"] as const;
export type ChatTab = (typeof CHAT_TABS)[number];

export function parseChatTab(raw: string | string[] | undefined): ChatTab {
  const value = Array.isArray(raw) ? raw[0] : raw;
  return CHAT_TABS.find((tab) => tab === value) ?? "waiting";
}

export interface ChatWatchTarget {
  conversationId: string;
  afterSeq: number;
}

export type StaffChatServerFrame =
  | {
      type: "ready";
      role: "visitor" | "staff";
      heartbeatSeconds: number;
      maxLifetimeSeconds: number;
    }
  | { type: "message"; conversationId: string; message: ChatMessage }
  | { type: "conversation"; conversation: StaffChatConversation }
  | { type: "summary"; waiting: number; open: number }
  | { type: "pong" }
  | { type: "error"; code: string; message: string };

export const CHAT_SUMMARY_EVENT = "chat-summary";

import { z } from "zod";

import { email, uuid } from "./common.ts";

/*
 * Chat over HTTP (api.md §23): the website widget's request bodies and the wire types both sides
 * use. Visitor routes only; the admin inbox's staff bodies arrive with GE-19.
 */

const page = z.string().max(300, "Use at most 300 characters.");
const messageBody = z
  .string()
  .trim()
  .min(1, "Write a message.")
  .max(2000, "Use at most 2,000 characters.");
const contactName = z
  .string()
  .trim()
  .min(1, "Enter your name.")
  .max(120, "Use at most 120 characters.");
const contactPhone = z
  .string()
  .trim()
  .min(3, "Use at least 3 characters.")
  .max(40, "Use at most 40 characters.");

export const chatSessionInput = z.strictObject({ page });
export type ChatSessionValues = z.infer<typeof chatSessionInput>;

export const chatMessageInput = z.strictObject({
  clientId: uuid,
  body: messageBody,
  page: page.optional(),
});
export type ChatMessageValues = z.infer<typeof chatMessageInput>;

export const chatQuickReplyInput = z.strictObject({
  clientId: uuid,
  page: page.optional(),
});
export type ChatQuickReplyValues = z.infer<typeof chatQuickReplyInput>;

export const chatQuickReplyCallInput = chatQuickReplyInput.extend({ botAnswerId: uuid });
export type ChatQuickReplyCallValues = z.infer<typeof chatQuickReplyCallInput>;

export const chatContactInput = z
  .strictObject({
    name: contactName,
    email: z.union([email, z.literal("")]).optional(),
    phone: z.union([contactPhone, z.literal("")]).optional(),
  })
  .refine((value) => Boolean(value.email || value.phone), {
    message: "Give at least one so we can reply if you leave.",
    path: ["email"],
  });
export type ChatContactValues = z.infer<typeof chatContactInput>;

export const chatContactNameInput = z.strictObject({ name: contactName });
export type ChatContactNameValues = z.infer<typeof chatContactNameInput>;

export const chatReadInput = z.strictObject({ seq: z.number().int().min(0) });
export type ChatReadValues = z.infer<typeof chatReadInput>;

// ---------------------------------------------------------------------------------------------
// Staff bodies and queries (api.md §23.3)
// ---------------------------------------------------------------------------------------------

const question = z
  .string()
  .trim()
  .min(1, "Write a question.")
  .max(120, "Use at most 120 characters.");
const botAnswerBody = z
  .string()
  .trim()
  .min(1, "Write an answer.")
  .max(1000, "Use at most 1,000 characters.");
const cannedTitle = z
  .string()
  .trim()
  .min(1, "Write a title.")
  .max(80, "Use at most 80 characters.");
const cataloguePosition = z.number().int().min(0).max(999);

export const chatStaffMessageInput = z.strictObject({
  clientId: uuid,
  body: messageBody,
});
export type ChatStaffMessageValues = z.infer<typeof chatStaffMessageInput>;

export const chatStaffMessageCallInput = chatStaffMessageInput.extend({ conversationId: uuid });
export type ChatStaffMessageCallValues = z.infer<typeof chatStaffMessageCallInput>;

export const chatBotAnswerInput = z.strictObject({
  question,
  answer: botAnswerBody,
  active: z.boolean().optional(),
});
export type ChatBotAnswerValues = z.infer<typeof chatBotAnswerInput>;

export const chatBotAnswerPatch = z.strictObject({
  question: question.optional(),
  answer: botAnswerBody.optional(),
  active: z.boolean().optional(),
  position: cataloguePosition.optional(),
});
export type ChatBotAnswerPatchValues = z.infer<typeof chatBotAnswerPatch>;

export const chatCannedReplyInput = z.strictObject({
  title: cannedTitle,
  body: messageBody,
  position: cataloguePosition.optional(),
});
export type ChatCannedReplyValues = z.infer<typeof chatCannedReplyInput>;

export const chatCannedReplyPatch = z.strictObject({
  title: cannedTitle.optional(),
  body: messageBody.optional(),
  position: cataloguePosition.optional(),
});
export type ChatCannedReplyPatchValues = z.infer<typeof chatCannedReplyPatch>;

export const chatListStatusValues = ["waiting", "open", "closed", "all"] as const;
export const chatListStatus = z.enum(chatListStatusValues);
export type ChatListStatus = z.infer<typeof chatListStatus>;

export const chatListQueryInput = z.strictObject({
  status: chatListStatus.optional(),
  q: z.string().trim().max(120, "Use at most 120 characters.").optional(),
  cursor: z.string().min(1).max(512).optional(),
  limit: z.number().int().min(1).max(200).optional(),
});
export type ChatListQueryValues = z.infer<typeof chatListQueryInput>;

export const chatDetailQueryInput = z.strictObject({
  afterSeq: z.number().int().min(0).optional(),
  limit: z.number().int().min(1).max(200).optional(),
});
export type ChatDetailQueryValues = z.infer<typeof chatDetailQueryInput>;

// ---------------------------------------------------------------------------------------------
// Wire types (api.md §23.1–§23.3)
// ---------------------------------------------------------------------------------------------

export const chatAuthorKindValues = ["visitor", "bot", "staff", "system"] as const;
export type ChatAuthorKind = (typeof chatAuthorKindValues)[number];

export const chatConversationStatusValues = ["open", "closed"] as const;
export type ChatConversationStatus = (typeof chatConversationStatusValues)[number];

export interface ChatMessage {
  id: number;
  seq: number;
  authorKind: ChatAuthorKind;
  authorName: string | null;
  body: string;
  botAnswerId: string | null;
  clientId: string | null;
  createdAt: string;
}

export interface VisitorChatContact {
  name: string;
  hasEmail: boolean;
  hasPhone: boolean;
}

export interface VisitorConversation {
  id: string;
  status: ChatConversationStatus;
  contact: VisitorChatContact | null;
  waiting: boolean;
  lastSeq: number;
  messages: ChatMessage[];
}

export interface ChatBotAnswerChip {
  id: string;
  question: string;
}

export interface ChatSession {
  greeting: string;
  botAnswers: ChatBotAnswerChip[];
  conversation: VisitorConversation | null;
  signedIn: boolean;
  staffOnline: boolean;
  socket: { available: boolean };
}

export interface ChatConversationEnvelope {
  conversation: VisitorConversation | null;
  staffOnline: boolean;
}

export interface ChatConversationWrite {
  conversation: VisitorConversation;
}

export interface ChatTicket {
  ticket: string;
  socketUrl: string;
  expiresAt: string;
}

// ---------------------------------------------------------------------------------------------
// Staff wire types (api.md §23.3, §24.2)
// ---------------------------------------------------------------------------------------------

export interface ChatSummary {
  waiting: number;
  open: number;
  oldestWaitingSince: string | null;
}

export interface StaffChatContact {
  name: string;
  email: string | null;
  phone: string | null;
}

export interface StaffChatGuest {
  id: string;
  name: string;
}

export interface StaffChatUserRef {
  userId: string;
  name: string;
}

export interface StaffChatConversation {
  id: string;
  status: ChatConversationStatus;
  createdAt: string;
  lastMessageAt: string;
  lastSeq: number;
  awaitingSince: string | null;
  firstStaffReplyAt: string | null;
  firstPage: string | null;
  contact: StaffChatContact | null;
  guest: StaffChatGuest | null;
  guestRestriction: "suspended" | "banned" | null;
  preview: string | null;
  closedAt: string | null;
  closedBy: StaffChatUserRef | null;
}

export interface StaffChatDetail {
  conversation: StaffChatConversation;
  messages: ChatMessage[];
}

export interface StaffChatMessageWrite {
  message: ChatMessage;
  conversation: StaffChatConversation;
}

export interface ChatBotAnswer {
  id: string;
  question: string;
  answer: string;
  position: number;
  active: boolean;
  updatedAt: string;
}

export interface ChatCannedReply {
  id: string;
  title: string;
  body: string;
  position: number;
  updatedAt: string;
}

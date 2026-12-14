import { z } from "zod";

import { currency, minorAmount, text, ticketPriority, ticketStatus, uuid } from "./common.ts";
import type { TicketPriority, TicketStatus } from "./common.ts";

/* Maintenance tickets (api.md §10). */

export const ticketInput = z.strictObject({
  propertyId: uuid,
  title: text(1, 200),
  description: text(0, 5000).optional(),
  priority: ticketPriority.optional(),
  assigneeUserId: uuid.optional(),
  vendorName: text(0, 200).optional(),
  costMinor: minorAmount().optional(),
  costCurrency: currency.optional(),
  cleaningTaskId: uuid.optional(),
});

export const ticketPatch = z.strictObject({
  title: text(1, 200).optional(),
  description: text(0, 5000).optional(),
  priority: ticketPriority.optional(),
  status: ticketStatus.optional(),
  assigneeUserId: uuid.nullable().optional(),
  vendorName: text(0, 200).nullable().optional(),
  costMinor: minorAmount().nullable().optional(),
  costCurrency: currency.nullable().optional(),
  cleaningTaskId: uuid.nullable().optional(),
});

export const commentInput = z.strictObject({
  body: text(1, 5000),
});

/* ---- response types ---- */

export interface Ticket {
  id: string;
  property: { id: string; name: string };
  title: string;
  description: string;
  priority: TicketPriority;
  status: TicketStatus;
  assignee: { userId: string; name: string } | null;
  vendorName: string | null;
  costMinor: number | null;
  costCurrency: string | null;
  reportedBy: { userId: string; name: string } | null;
  cleaningTaskId: string | null;
  commentCount: number;
  photoCount: number;
  resolvedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface Comment {
  id: string;
  author: { userId: string; name: string };
  body: string;
  createdAt: string;
}

export interface TicketDetail {
  ticket: Ticket;
  comments: Comment[];
}

export type TicketInput = z.infer<typeof ticketInput>;
export type TicketPatch = z.infer<typeof ticketPatch>;
export type CommentInput = z.infer<typeof commentInput>;

import { z } from "zod";

import { cleaningStatus, isoDate, text, uuid } from "./common.ts";
import type { CleaningKind, CleaningStatus } from "./common.ts";

/* Cleaning tasks (api.md §9). */

export const cleaningTaskInput = z.strictObject({
  propertyId: uuid,
  scheduledFor: isoDate,
  assigneeUserId: uuid.optional(),
  notes: text(0, 2000).optional(),
});

export const cleaningTaskPatch = z.strictObject({
  scheduledFor: isoDate.optional(),
  assigneeUserId: uuid.nullable().optional(),
  notes: text(0, 2000).optional(),
});

export const cleaningStatusInput = z
  .strictObject({
    status: cleaningStatus,
    issueNote: text(0, 2000).optional(),
  })
  .refine((value) => value.status !== "issue" || (value.issueNote ?? "").trim().length > 0, {
    path: ["issueNote"],
    message: "issueNote is required when status is issue",
  });

export const cleaningItemPatch = z.strictObject({
  done: z.boolean(),
});

/* ---- response types ---- */

export interface CleaningItem {
  id: string;
  position: number;
  label: string;
  done: boolean;
  doneAt: string | null;
}

export interface CleaningTask {
  id: string;
  kind: CleaningKind;
  status: CleaningStatus;
  scheduledFor: string;
  property: {
    id: string;
    name: string;
    checkOutTime: string;
    checkInTime: string;
    address: {
      line1: string;
      line2: string;
      city: string;
      region: string;
      postalCode: string;
      countryCode: string | null;
    };
    access: { visible: boolean; wifiPassword: string | null; doorCode: string | null };
  };
  reservationId: string | null;
  nextCheckIn: string | null;
  assignee: { userId: string; name: string } | null;
  notes: string;
  issueNote: string;
  items: CleaningItem[];
  progress: { done: number; total: number };
  photoCount: number;
  startedAt: string | null;
  completedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export type CleaningTaskInput = z.infer<typeof cleaningTaskInput>;
export type CleaningTaskPatch = z.infer<typeof cleaningTaskPatch>;
export type CleaningStatusInput = z.infer<typeof cleaningStatusInput>;

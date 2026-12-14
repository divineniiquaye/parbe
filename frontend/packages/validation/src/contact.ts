import { z } from "zod";

import { email } from "./common.ts";

/* Website contact form and the staff inbox (api.md §3.4, §15.7). */

const contactPhone = z
  .string()
  .trim()
  .min(3, "Use at least 3 characters.")
  .max(40, "Use at most 40 characters.");

export const contactInput = z.strictObject({
  name: z.string().trim().min(1, "Enter your name.").max(120, "Use at most 120 characters."),
  email,
  phone: contactPhone.optional(),
  subject: z.string().trim().min(1, "Choose a subject.").max(120, "Use at most 120 characters."),
  message: z
    .string()
    .trim()
    .min(10, "Write at least 10 characters.")
    .max(4000, "Use at most 4000 characters."),
});

export type ContactValues = z.infer<typeof contactInput>;

export const contactMessageStatusValues = ["new", "read", "closed"] as const;
export type ContactMessageStatus = (typeof contactMessageStatusValues)[number];

export interface ContactMessage {
  id: string;
  name: string;
  email: string;
  phone: string | null;
  subject: string;
  message: string;
  status: ContactMessageStatus;
  handledBy: { userId: string; name: string } | null;
  createdAt: string;
  updatedAt: string;
}

export interface ContactMessagePage {
  data: ContactMessage[];
  nextCursor: string | null;
}

import { z } from "zod";

/*
 * Which phone numbers each admin form accepts (NT-06, design-tokens.md §9.4, providers.md §4.1). The
 * number is typed, formatted and parsed by PhoneInput and the @superhost/validation helpers, and
 * numbers cross every boundary as E.164. This file only decides what each form may send and the
 * sentence it shows. Pure, so `node --test` runs it.
 */
import {
  isGhanaMobile,
  matchesPrefix,
  optionalPhoneSchema,
  parsePhone,
} from "@superhost/validation";

export const GHANA_PHONE_MESSAGE =
  "Use a Ghana mobile number, such as 024 123 4567 or +233 24 123 4567.";

export const SMS_SIGN_IN_MESSAGE = "SMS codes work for Ghana mobile numbers. Use email instead.";

export const PHONE_FORMAT_MESSAGE =
  "Enter a valid phone number, in international format such as +233 24 123 4567.";

export const GHANA_PREFIXES: readonly string[] = ["+233"];

const E164 = /^\+[1-9]\d{7,14}$/;

type FieldValue = FormDataEntryValue | string | null | undefined;

function asText(value: FieldValue): string {
  return typeof value === "string" ? value : "";
}

export function smsCodeNumber(value: FieldValue): string | null {
  const e164 = asText(value);
  return isGhanaMobile(e164) ? e164 : null;
}

export function invitePhoneNumber(value: FieldValue): string | null {
  const e164 = asText(value);
  return E164.test(e164) && matchesPrefix(e164, GHANA_PREFIXES) ? e164 : null;
}

export const guestPhoneField = z.object({ guestPhone: optionalPhoneSchema.nullish() });

export function storedGuestPhone(stored: string | null | undefined): string | null {
  if (!stored) return null;
  return parsePhone(stored).ok ? stored : null;
}

export interface GuestPhoneEdit {
  readonly stored: string | null;
  readonly edited: boolean;
  readonly e164: string | null;
  readonly valid: boolean;
}

export function guestPhoneSave(edit: GuestPhoneEdit): { guestPhone?: string | null } {
  if (!edit.edited) return {};
  if (edit.e164) return { guestPhone: edit.e164 };
  if (!edit.valid) return {};
  if (edit.stored && storedGuestPhone(edit.stored) === null) return {};
  return { guestPhone: null };
}

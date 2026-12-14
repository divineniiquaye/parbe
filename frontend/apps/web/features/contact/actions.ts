"use server";

import { contactInput } from "@superhost/validation";

import { ApiError, publicWrite } from "../../lib/api";
import { contactPhoneFrom } from "./contact-phone";
import type { ContactFormState } from "./types";

function text(formData: FormData, key: string): string {
  const value = formData.get(key);
  return typeof value === "string" ? value : "";
}

function fieldMessages(error: ApiError): Record<string, string> | undefined {
  const fields = error.details.fields;
  if (fields === null || typeof fields !== "object" || Array.isArray(fields)) return undefined;
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(fields)) {
    if (typeof value === "string" && value.length > 0) out[key] = value;
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

export async function submitContactAction(
  _previous: ContactFormState,
  formData: FormData,
): Promise<ContactFormState> {
  // The phone is E.164 or nothing (design-tokens.md §9.4); anything else is refused before the call.
  const phone = contactPhoneFrom(text(formData, "phone").trim());
  const parsed = contactInput.safeParse({
    name: text(formData, "name"),
    email: text(formData, "email"),
    phone: phone.ok ? phone.phone : undefined,
    subject: text(formData, "subject"),
    message: text(formData, "message"),
  });
  if (!parsed.success || !phone.ok) {
    const fields: Record<string, string> = {};
    if (!phone.ok) fields.phone = phone.message;
    if (!parsed.success) {
      for (const issue of parsed.error.issues) {
        const key = issue.path[0];
        if (typeof key === "string" && fields[key] === undefined) fields[key] = issue.message;
      }
    }
    const first = !phone.ok
      ? phone.message
      : parsed.success
        ? undefined
        : parsed.error.issues[0]?.message;
    return {
      error: first ?? "Check the details and try again.",
      fields,
    };
  }

  try {
    await publicWrite<{ received: boolean }>("/v1/public/contact", {
      method: "POST",
      body: parsed.data,
    });
    return { sent: true };
  } catch (error) {
    if (error instanceof ApiError) {
      if (error.status === 429) {
        const seconds = error.details.retryAfterSeconds;
        const wait =
          typeof seconds === "number" && seconds > 0
            ? ` Try again in ${Math.ceil(seconds / 60)} minute${Math.ceil(seconds / 60) === 1 ? "" : "s"}.`
            : " Try again later.";
        return { error: `We already have a message from you.${wait}` };
      }
      if (error.status === 400 && error.details.fields) {
        return {
          error: "Check the highlighted fields.",
          fields: fieldMessages(error),
        };
      }
      return { error: "We could not send your message. Try again in a moment." };
    }
    return { error: "We could not send your message. Try again in a moment." };
  }
}

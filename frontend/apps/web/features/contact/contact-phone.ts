import { optionalPhoneSchema } from "@superhost/validation";

/*
 * The phone a guest or visitor gives on a form (design-tokens.md §9.4). The PhoneInput sends E.164
 * or nothing; the server action checks it again with the shared schema, so a forged value is refused
 * with the same sentence the schema gives. Pure, so `node --test` runs it.
 */

export type ContactPhone =
  | { readonly ok: true; readonly phone: string | undefined }
  | { readonly ok: false; readonly message: string };

export function contactPhoneFrom(raw: string | undefined): ContactPhone {
  const parsed = optionalPhoneSchema.safeParse(raw ?? "");
  if (!parsed.success) {
    return {
      ok: false,
      message: parsed.error.issues[0]?.message ?? "Enter a valid phone number.",
    };
  }
  return { ok: true, phone: parsed.data === "" ? undefined : parsed.data };
}

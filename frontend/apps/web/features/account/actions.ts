"use server";

import { revalidatePath } from "next/cache";

import { type GuestMe, guestProfilePatch } from "@superhost/validation";

import { ApiError, guestApi } from "../../lib/api";
import type { UpdateNameResult } from "./types";

/*
 * `PATCH /v1/guest/me` (api.md §16) with the shared guest schema EB-11 owns. The account form calls
 * this after `authClient.updateUser`, so the Better Auth name (and the next JWT claim) and the API's
 * mirror change together. The browser never calls the Rust API.
 */
export async function updateNameAction(
  _previous: UpdateNameResult | null,
  formData: FormData,
): Promise<UpdateNameResult> {
  const parsed = guestProfilePatch.safeParse({ name: formData.get("name") });
  if (!parsed.success) {
    const message = parsed.error.issues[0]?.message ?? "Enter your name.";
    return { ok: false, error: message, fields: { name: message } };
  }

  try {
    const me = await guestApi<GuestMe>("/v1/guest/me", {
      method: "PATCH",
      body: { name: parsed.data.name },
    });
    revalidatePath("/account");
    return { ok: true, name: me.name };
  } catch (error) {
    // A 401 redirects from `lib/api.ts`; anything else is the API's plain message.
    if (error instanceof ApiError) {
      return { ok: false, error: error.message || "Your name was not saved. Try again." };
    }
    throw error;
  }
}

"use server";

import { APIError } from "better-auth/api";
import { revalidatePath } from "next/cache";
import { headers } from "next/headers";

import { type ActionResult, failure } from "@/lib/action-result";
import { auth } from "@/lib/auth";

/*
 * The sign-in code for new devices (SEC-02, data-model.md §9.1). One switch per person, shared by the
 * web account and the admin settings. Turning it off signs no one out: the auth host only changes what
 * the next password sign-in asks for. The own-user check is the endpoint's session middleware.
 */

export async function setDeviceCodeAction(enabled: boolean): Promise<ActionResult> {
  if (typeof enabled !== "boolean") return failure("Choose on or off.");
  try {
    await auth.api.setNewDeviceCode({ body: { enabled }, headers: await headers() });
  } catch (error) {
    if (error instanceof APIError && error.statusCode === 401) {
      return failure("Sign in again to change this setting.");
    }
    return failure("The setting was not saved. Try again in a moment.");
  }
  revalidatePath("/settings");
  revalidatePath("/dashboard");
  return { ok: true, data: undefined };
}

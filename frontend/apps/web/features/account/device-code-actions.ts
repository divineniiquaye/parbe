"use server";

import { APIError } from "better-auth/api";
import { revalidatePath } from "next/cache";
import { headers } from "next/headers";

import { auth } from "../../lib/auth";

/*
 * The sign-in code for new devices (SEC-02, data-model.md §9.1). One switch per person, shared by the web
 * account and the admin settings. Turning it off signs no one out; it changes what the next password
 * sign-in asks for. The endpoint's session middleware makes the change the caller's own.
 */

export type DeviceCodeResult = { ok: true } | { ok: false; error: string };

export async function setDeviceCodeAction(enabled: boolean): Promise<DeviceCodeResult> {
  if (typeof enabled !== "boolean") return { ok: false, error: "Choose on or off." };
  try {
    await auth.api.setNewDeviceCode({ body: { enabled }, headers: await headers() });
  } catch (error) {
    if (error instanceof APIError && error.statusCode === 401) {
      return { ok: false, error: "Sign in again to change this setting." };
    }
    return { ok: false, error: "The setting was not saved. Try again in a moment." };
  }
  revalidatePath("/account");
  return { ok: true };
}

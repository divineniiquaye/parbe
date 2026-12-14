"use server";

import { APIError } from "better-auth/api";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { auth } from "@/lib/auth";
import { safeAdminNext } from "@/lib/next-path";

import { resendCodeSchema, signInSchema, signUpSchema, verifyEmailSchema } from "./schema";

function isUnverified(error: APIError): boolean {
  return (error.body as { code?: string } | undefined)?.code === "EMAIL_NOT_VERIFIED";
}

function verifyUrl(email: string, next = "/dashboard"): string {
  const query = new URLSearchParams({ email, next });
  return `/verify?${query.toString()}`;
}

export async function signInAction(
  _previous: ActionResult | null,
  formData: FormData,
): Promise<ActionResult> {
  const parsed = signInSchema.safeParse({
    email: formData.get("email"),
    password: formData.get("password"),
    next: formData.get("next") ?? "",
  });
  if (!parsed.success) return invalidInput(parsed.error);
  const email = parsed.data.email.trim().toLowerCase();
  const next = safeAdminNext(parsed.data.next);

  try {
    await auth.api.signInEmail({
      body: { email, password: parsed.data.password },
      headers: await headers(),
    });
  } catch (error) {
    if (error instanceof APIError) {
      // A correct password on an unverified account: finish verification instead of refusing.
      if (isUnverified(error)) redirect(verifyUrl(email, next));
      if (error.statusCode === 429) {
        return failure("Too many sign-in tries. Wait a few minutes, then try again.");
      }
      return failure("Email or password is wrong.");
    }
    // oxlint-disable-next-line no-console -- operator log: error name only, never credentials
    console.error("sign-in failed", error instanceof Error ? error.name : "unknown");
    return failure("Sign-in failed. Try again in a moment.");
  }

  redirect(next);
}

export async function signUpAction(
  _previous: ActionResult | null,
  formData: FormData,
): Promise<ActionResult> {
  const parsed = signUpSchema.safeParse({
    name: formData.get("name"),
    email: formData.get("email"),
    password: formData.get("password"),
  });
  if (!parsed.success) return invalidInput(parsed.error);
  const email = parsed.data.email.trim().toLowerCase();

  try {
    await auth.api.signUpEmail({ body: { ...parsed.data, email }, headers: await headers() });
  } catch (error) {
    if (error instanceof APIError && error.statusCode === 422) {
      return failure("An account with this email already exists. Sign in instead.");
    }
    // oxlint-disable-next-line no-console -- operator log: error name only, never credentials
    console.error("sign-up failed", error instanceof Error ? error.name : "unknown");
    return failure("Sign-up failed. Check the details and try again.");
  }
  redirect(verifyUrl(email));
}

export async function verifyEmailAction(
  _previous: ActionResult | null,
  formData: FormData,
): Promise<ActionResult> {
  const parsed = verifyEmailSchema.safeParse({
    email: formData.get("email"),
    code: formData.get("code"),
  });
  if (!parsed.success) return invalidInput(parsed.error);
  const email = parsed.data.email.trim().toLowerCase();

  const next = safeAdminNext(formData.get("next")?.toString());
  try {
    await auth.api.verifyEmailOTP({
      body: { email, otp: parsed.data.code },
      headers: await headers(),
    });
  } catch (error) {
    if (error instanceof APIError) {
      if (error.statusCode === 429) {
        return failure("Too many tries. Wait a minute, then enter the newest code.");
      }
      return failure("That code is wrong or has expired. Ask for a new one.");
    }
    return failure("The code could not be checked. Try again in a moment.");
  }
  redirect(next === "/dashboard" ? "/onboarding" : `/onboarding?next=${encodeURIComponent(next)}`);
}

export async function resendCodeAction(
  _previous: ActionResult<{ message: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ message: string }>> {
  const parsed = resendCodeSchema.safeParse({ email: formData.get("email") });
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    await auth.api.sendVerificationOTP({
      body: { email: parsed.data.email.trim().toLowerCase(), type: "email-verification" },
      headers: await headers(),
    });
  } catch (error) {
    if (error instanceof APIError && error.statusCode === 429) {
      return failure("A code was just sent. Wait a minute before asking for another.");
    }
    return failure("A new code could not be sent. Try again in a moment.");
  }
  return { ok: true, data: { message: "A new code is on its way. It expires in five minutes." } };
}

export async function signOutAction(): Promise<void> {
  await auth.api.signOut({ headers: await headers() });
  redirect("/sign-in");
}

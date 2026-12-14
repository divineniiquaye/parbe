"use server";

import { APIError } from "better-auth/api";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { auth } from "@/lib/auth";
import { safeAdminNext } from "@/lib/next-path";

import { type CodeStep, codeStepFrom, deviceCodeMessage } from "./device-code";
import {
  deviceCodeSchema,
  resendCodeSchema,
  signInSchema,
  signUpSchema,
  verifyEmailSchema,
} from "./schema";

function isUnverified(error: APIError): boolean {
  return (error.body as { code?: string } | undefined)?.code === "EMAIL_NOT_VERIFIED";
}

function verifyUrl(email: string, next = "/dashboard"): string {
  const query = new URLSearchParams({ email, next });
  return `/verify?${query.toString()}`;
}

export async function signInAction(
  _previous: ActionResult<CodeStep | undefined> | null,
  formData: FormData,
): Promise<ActionResult<CodeStep | undefined>> {
  const parsed = signInSchema.safeParse({
    email: formData.get("email"),
    password: formData.get("password"),
    next: formData.get("next") ?? "",
  });
  if (!parsed.success) return invalidInput(parsed.error);
  const email = parsed.data.email.trim().toLowerCase();
  const next = safeAdminNext(parsed.data.next);

  let answer: unknown;
  try {
    answer = await auth.api.signInEmail({
      body: { email, password: parsed.data.password },
      headers: await headers(),
    });
  } catch (error) {
    if (error instanceof APIError) {
      // A correct password on an unverified account: finish verification instead of refusing.
      if (isUnverified(error)) redirect(verifyUrl(email, next));
      // Our own refusals (locked, no usable channel, could not send) say what to do next.
      const message = deviceCodeMessage(error.body);
      if (message) return failure(message);
      return failure("Email or password is wrong.");
    }
    // oxlint-disable-next-line no-console -- operator log: error name only, never credentials
    console.error("sign-in failed", error instanceof Error ? error.name : "unknown");
    return failure("Sign-in failed. Try again in a moment.");
  }

  const step = codeStepFrom(answer, true);
  if (step) return { ok: true, data: step };
  redirect(next);
}

export async function verifyDeviceCodeAction(
  _previous: ActionResult | null,
  formData: FormData,
): Promise<ActionResult> {
  const parsed = deviceCodeSchema.safeParse({ code: formData.get("code") });
  if (!parsed.success) return invalidInput(parsed.error);
  const next = safeAdminNext(formData.get("next")?.toString());

  try {
    await auth.api.verifyDeviceCode({ body: { code: parsed.data.code }, headers: await headers() });
  } catch (error) {
    if (error instanceof APIError) {
      return failure(deviceCodeMessage(error.body) ?? "That code did not work. Try again.");
    }
    return failure("The code could not be checked. Try again in a moment.");
  }
  redirect(next);
}

export async function resendDeviceCodeAction(): Promise<ActionResult<CodeStep>> {
  try {
    const answer = await auth.api.resendDeviceCode({ headers: await headers() });
    const step = codeStepFrom(answer, false);
    if (step) return { ok: true, data: step };
    return failure("A new code could not be sent. Try again in a moment.");
  } catch (error) {
    if (error instanceof APIError) {
      return failure(deviceCodeMessage(error.body) ?? "A new code could not be sent. Try again.");
    }
    return failure("A new code could not be sent. Try again in a moment.");
  }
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

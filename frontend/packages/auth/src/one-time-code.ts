// One-time codes. Better Auth makes and verifies the code; this hands it to the Rust API, which
// sends it through the provider the owner configured (Plunk or AppStract). The code is never written
// to a log here, and the API logs the send without it (api.md §19.1, providers.md §0).
//
// Development only: when APP_ENV is exactly `development`, the code is printed to this server's
// console so a local sign-up can be finished. Any other value (including unset) prints nothing.

import type { AuthEnv } from "./env.ts";

export type OneTimeCodePurpose =
  | "sign-in"
  | "email-verification"
  | "phone-verification"
  | "password-reset";

export interface OneTimeCodeRequest {
  channel: "email" | "sms";
  to: string;
  code: string;
  purpose: OneTimeCodePurpose;
}

export async function sendOneTimeCode(
  { channel, to, code, purpose }: OneTimeCodeRequest,
  env: AuthEnv = process.env,
): Promise<void> {
  const base = env.SUPERHOST_API_URL?.trim();
  const token = env.INTERNAL_SERVICE_TOKEN;
  if (!base || !token) {
    throw new Error("Codes cannot be sent: the API is not configured for this environment.");
  }

  const url = new URL("/internal/otp", base);
  const development = env.APP_ENV === "development";
  if (url.protocol !== "https:" && !development) {
    throw new Error("Codes cannot be sent: the API address must use https outside development.");
  }

  const response = await fetch(url, {
    method: "POST",
    headers: { authorization: `Bearer ${token}`, "content-type": "application/json" },
    body: JSON.stringify({ channel, to, code, purpose }),
    cache: "no-store",
    // A redirect would carry both the bearer token and the code to another host.
    redirect: "error",
  });
  if (!response.ok) {
    throw new Error("The code could not be sent. Try again in a moment.");
  }

  if (development) {
    // Local only; APP_ENV must say exactly `development`.
    // oxlint-disable-next-line no-console -- development-only code line, never in production
    console.info(`[development only] ${purpose} code for ${channel}: ${code}`);
  }
}

// One-time codes for email verification, sign-in and password reset. Better Auth makes and checks the
// code; this hands it to the mail sender the app registers with `setMailSender`. No provider is built
// in: until a sender is registered, production refuses to send, so sign-up and reset fail closed.
//
// Development only: when APP_ENV is exactly `development`, the code is printed to this server's
// console so a local sign-up can be finished. Any other value (including unset) prints nothing.

import type { AuthEnv } from "./env.ts";

export type OneTimeCodePurpose = "sign-in" | "email-verification" | "password-reset";

export interface OneTimeCodeRequest {
  to: string;
  code: string;
  purpose: OneTimeCodePurpose;
}

export type MailSender = (message: OneTimeCodeRequest) => Promise<void>;

let sender: MailSender | undefined;

// Register the provider once, on the server, where the app configures its mail. Pass undefined to clear it.
export function setMailSender(next: MailSender | undefined): void {
  sender = next;
}

export async function sendOneTimeCode(
  request: OneTimeCodeRequest,
  env: AuthEnv = process.env,
): Promise<void> {
  const development = env.APP_ENV === "development";
  if (development) {
    // oxlint-disable-next-line no-console -- development-only line, never in production
    console.info(`[development only] ${request.purpose} code for ${request.to}: ${request.code}`);
  }
  if (!sender) {
    if (development) return;
    throw new Error("Codes cannot be sent: no mail sender is registered for this environment.");
  }
  await sender(request);
}

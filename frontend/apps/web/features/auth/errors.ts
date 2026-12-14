/*
 * The sentence a guest reads when Better Auth refuses. Better Auth answers with a status and a
 * `{ code, message }` body; its 429 carries `X-Retry-After`, but the same-origin proxy returns the
 * status and body only, so the wait comes from the rate-limit windows of development-plan §13.4
 * (the maximum wait for that endpoint). Every message is plain, says what to do next and is shown
 * in an aria-live region.
 */

export type AuthFlow =
  | "password-sign-in"
  | "password-sign-up"
  | "email-code"
  | "sms-code"
  | "verify-code"
  | "password-reset"
  | "profile";

const RETRY_SECONDS: Record<AuthFlow, number> = {
  "password-sign-in": 60,
  "password-sign-up": 60,
  "email-code": 60,
  "sms-code": 60,
  "verify-code": 60,
  "password-reset": 300,
  profile: 60,
};

export interface AuthFailure {
  message: string;
  retrySeconds?: number;
}

interface ErrorShape {
  status?: number;
  code?: string;
}

function shape(value: unknown): ErrorShape {
  if (typeof value !== "object" || value === null) return {};
  const record = value as Record<string, unknown>;
  return {
    status: typeof record.status === "number" ? record.status : undefined,
    code: typeof record.code === "string" ? record.code : undefined,
  };
}

export function authErrorCode(value: unknown): string | undefined {
  return shape(value).code;
}

const CODE_FLOWS: ReadonlySet<AuthFlow> = new Set<AuthFlow>([
  "email-code",
  "sms-code",
  "verify-code",
  "password-reset",
]);

export function deviceCodeFailure(value: unknown): AuthFailure | null {
  if (typeof value !== "object" || value === null) return null;
  const { code, message } = value as { code?: unknown; message?: unknown };
  if (typeof code !== "string" || !code.startsWith("CODE_") || typeof message !== "string") {
    return null;
  }
  return { message };
}

export function describeAuthError(value: unknown, flow: AuthFlow): AuthFailure {
  const { status, code } = shape(value);

  if (status === 429) {
    const seconds = RETRY_SECONDS[flow];
    return {
      message: `Too many attempts. Try again in ${seconds} seconds.`,
      retrySeconds: seconds,
    };
  }
  if (status === 503) {
    return {
      message:
        "Sending codes is not set up on this site yet. Use a password instead, or contact us for help.",
    };
  }

  switch (code) {
    case "EMAIL_NOT_VERIFIED":
      return { message: "Check your email first. We are sending you a new code." };
    case "INVALID_EMAIL_OR_PASSWORD":
      return { message: "That email and password do not match." };
    case "USER_ALREADY_EXISTS":
    case "EMAIL_ALREADY_EXISTS":
      return { message: "An account with this email already exists. Sign in instead." };
    case "INVALID_EMAIL":
      return { message: "That email address is not valid. Check it and try again." };
    case "PASSWORD_TOO_SHORT":
      return { message: "Use a password of at least 10 characters." };
    case "PASSWORD_TOO_LONG":
      return { message: "Use a password of at most 128 characters." };
    case "INVALID_OTP":
      return { message: "That code is wrong. Check the six digits and try again." };
    case "OTP_EXPIRED":
      return { message: "That code has expired. Ask for a new one." };
    case "TOO_MANY_ATTEMPTS":
      return { message: "Too many wrong codes. Ask for a new one." };
    case "INVALID_PHONE_NUMBER":
      return { message: "Enter your number without the country code or leading zero." };
    case "PHONE_NUMBER_NOT_EXIST":
      return { message: "That number has no account yet. Sign up first, or use your email." };
    case "PHONE_NUMBER_NOT_VERIFIED":
      return { message: "That number is not verified yet. Ask for a new code." };
    default:
      break;
  }

  if (status !== undefined && status >= 500) {
    return CODE_FLOWS.has(flow)
      ? { message: "The code could not be sent. Try again in a moment." }
      : { message: "Signing in is not working right now. Try again in a moment." };
  }
  if (status === 401) {
    return { message: "Your session has ended. Sign in again." };
  }
  return { message: "That did not work. Check the details and try again." };
}

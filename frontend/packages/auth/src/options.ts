// The one Better Auth configuration both apps use (development-plan §13.3). The admin mounts the
// handler; the web builds an instance only for `getSession`/`getToken`. Same secret, same database,
// same issuer: one session for guests and staff, and one JWT for the Rust API to verify.

import { betterAuth } from "better-auth";
import type { BetterAuthOptions } from "better-auth";
import { nextCookies } from "better-auth/next-js";
import { emailOTP } from "better-auth/plugins/email-otp";
import { jwt } from "better-auth/plugins/jwt";
import { phoneNumber } from "better-auth/plugins/phone-number";
import { Pool } from "pg";

import { databaseUrl } from "./database-url.ts";
import { type DeliverCode, deviceTrust } from "./device-trust.ts";
import type { AuthEnv } from "./env.ts";
import { listValue } from "./env.ts";
import { sendOneTimeCode } from "./one-time-code.ts";
import { placeholderEmail } from "./placeholder.ts";
import { pgPurgeStore, purgeExpiredSessions } from "./sessions.ts";

const MINUTE = 60;
const FIVE_MINUTES = 300;

export interface AuthSeams {
  deliverDeviceCode?: DeliverCode;
  devicePool?: Pool;
  generateDeviceCode?: () => string;
}

export function authOptions(env: AuthEnv, seams: AuthSeams = {}) {
  const baseURL = env.BETTER_AUTH_URL?.trim() || undefined;
  const development = env.APP_ENV === "development";
  const cookieDomain = env.AUTH_COOKIE_DOMAIN?.trim();
  const webOrigins = listValue(env.WEB_ORIGINS);
  const database = new Pool({ connectionString: databaseUrl(env.DATABASE_URL) });

  return {
    database,
    secret: env.BETTER_AUTH_SECRET,
    baseURL,
    trustedOrigins: [
      ...new Set([baseURL, ...webOrigins].filter((origin): origin is string => Boolean(origin))),
    ],
    emailAndPassword: {
      enabled: true,
      minPasswordLength: 10,
      maxPasswordLength: 128,
      // Sign-up alone never signs anyone in, and an unverified address cannot sign in.
      requireEmailVerification: true,
      autoSignIn: false,
    },
    emailVerification: {
      // Verifying the emailed code is what creates the session (EB-09, §13.3).
      autoSignInAfterVerification: true,
    },
    user: {
      // A phone-only guest keeps the unverified placeholder address, so invitations stay refused.
      changeEmail: { enabled: false },
    },
    databaseHooks: {
      session: {
        create: {
          // data-model.md §9.1: each sign-in removes expired sessions (no cron). A failed purge never
          // blocks the sign-in, and its error is not logged: it can carry SQL parameters.
          after: async (session) => {
            try {
              await purgeExpiredSessions(pgPurgeStore(database), session.userId);
            } catch {
              // The next sign-in tries again.
            }
          },
        },
      },
    },
    advanced: {
      useSecureCookies: !development,
      crossSubDomainCookies: cookieDomain
        ? { enabled: true, domain: cookieDomain }
        : { enabled: false },
      ipAddress: {
        // Set by the web proxy after the proxy token check; `x-forwarded-for` is the local fallback.
        ipAddressHeaders: ["x-ebaar-client-ip", "x-forwarded-for"],
      },
    },
    // development-plan §13.4. Database storage keeps the counters across serverless instances.
    rateLimit: {
      enabled: true,
      storage: "database",
      window: MINUTE,
      max: 100,
      customRules: {
        "/sign-in/email": { window: MINUTE, max: 5 },
        "/sign-up/email": { window: MINUTE, max: 3 },
        "/email-otp/send-verification-otp": { window: MINUTE, max: 3 },
        "/email-otp/request-email-change": { window: MINUTE, max: 3 },
        "/phone-number/send-otp": { window: MINUTE, max: 3 },
        "/email-otp/*": { window: MINUTE, max: 10 },
        "/phone-number/verify": { window: MINUTE, max: 10 },
        // SEC-02: the sign-in code for a new device (device-trust.ts). Each wrong code also counts
        // against its challenge, which locks for ten minutes.
        "/device-code/verify": { window: MINUTE, max: 10 },
        "/device-code/resend": { window: MINUTE, max: 3 },
        "/device-code/*": { window: MINUTE, max: 10 },
        // Better Auth 1.7.28's reset request paths; the §13.4 name plus the real ones, so a
        // rename in the library cannot silently drop the limit.
        "/forget-password": { window: FIVE_MINUTES, max: 3 },
        "/forget-password/*": { window: FIVE_MINUTES, max: 3 },
        "/request-password-reset": { window: FIVE_MINUTES, max: 3 },
        "/email-otp/request-password-reset": { window: FIVE_MINUTES, max: 3 },
      },
    },
    plugins: [
      emailOTP({
        otpLength: 6,
        expiresIn: FIVE_MINUTES,
        allowedAttempts: 3,
        sendVerificationOnSignUp: true,
        overrideDefaultEmailVerification: true,
        // The OTP flow verifies the new address before it is written. The core `user.changeEmail`
        // link flow stays disabled; this is the only email change the portal offers.
        changeEmail: { enabled: true },
        sendVerificationOTP: ({ email, otp, type }) =>
          sendOneTimeCode(
            {
              channel: "email",
              to: email,
              code: otp,
              purpose:
                type === "sign-in"
                  ? "sign-in"
                  : type === "forget-password"
                    ? "password-reset"
                    : "email-verification",
            },
            env,
          ),
      }),
      phoneNumber({
        otpLength: 6,
        expiresIn: FIVE_MINUTES,
        allowedAttempts: 3,
        phoneNumberValidator: (value) => /^\+[1-9]\d{7,14}$/.test(value),
        signUpOnVerification: {
          getTempEmail: () => placeholderEmail(),
          getTempName: (phone) => phone,
        },
        sendOTP: ({ phoneNumber: to, code }) =>
          sendOneTimeCode({ channel: "sms", to, code, purpose: "phone-verification" }, env),
      }),
      jwt({
        jwt: {
          issuer: baseURL,
          audience: baseURL,
          expirationTime: "15m",
          definePayload: ({ user }) => ({
            email: user.email,
            name: user.name,
            emailVerified: user.emailVerified === true,
            phoneNumber: typeof user.phoneNumber === "string" ? user.phoneNumber : undefined,
            phoneNumberVerified: user.phoneNumberVerified === true,
          }),
        },
      }),
      // SEC-02: a password sign-in from a new device needs a code (device-trust.ts). Before nextCookies,
      // so its cookies reach the Next.js response.
      deviceTrust({
        secret: env.BETTER_AUTH_SECRET ?? "",
        pool: seams.devicePool ?? database,
        deliver:
          seams.deliverDeviceCode ??
          ((channel, to, code) => sendOneTimeCode({ channel, to, code, purpose: "sign-in" }, env)),
        code: seams.generateDeviceCode,
      }),
      // Must stay last: it applies Set-Cookie to the Next.js response.
      nextCookies(),
    ],
  } satisfies BetterAuthOptions;
}

export function createAuth(env: AuthEnv) {
  return betterAuth(authOptions(env));
}

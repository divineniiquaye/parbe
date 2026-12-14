// The one Better Auth configuration both apps use. The admin mounts the handler; the web builds an
// instance only for `getSession`/`getToken`. Same secret, same database, same issuer: one session for
// every signed-in user, and one JWT for the Rust API to verify.

import { betterAuth } from "better-auth";
import type { BetterAuthOptions } from "better-auth";
import { nextCookies } from "better-auth/next-js";
import { emailOTP } from "better-auth/plugins/email-otp";
import { jwt } from "better-auth/plugins/jwt";
import { Pool } from "pg";

import { databaseUrl } from "./database-url.ts";
import type { AuthEnv } from "./env.ts";
import { listValue } from "./env.ts";
import { sendOneTimeCode } from "./one-time-code.ts";
import { pgPurgeStore, purgeExpiredSessions } from "./sessions.ts";

const MINUTE = 60;
const FIVE_MINUTES = 300;

export function authOptions(env: AuthEnv) {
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
      // Verifying the emailed code is what creates the session.
      autoSignInAfterVerification: true,
    },
    user: {
      changeEmail: { enabled: false },
    },
    databaseHooks: {
      session: {
        create: {
          // Each sign-in removes expired sessions (no scheduled job). A failed purge never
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
        ipAddressHeaders: ["x-parbe-client-ip", "x-forwarded-for"],
      },
    },
    // Database storage keeps the counters across serverless instances.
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
        "/email-otp/*": { window: MINUTE, max: 10 },
        // Better Auth 1.7.28's reset request paths; the documented name plus the real ones, so a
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
        // link flow stays disabled; this is the only email change the admin app offers.
        changeEmail: { enabled: true },
        sendVerificationOTP: ({ email, otp, type }) =>
          sendOneTimeCode(
            {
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
      jwt({
        jwt: {
          issuer: baseURL,
          audience: baseURL,
          expirationTime: "15m",
          definePayload: ({ user }) => ({
            email: user.email,
            name: user.name,
            emailVerified: user.emailVerified === true,
          }),
        },
      }),
      // Must stay last: it applies Set-Cookie to the Next.js response.
      nextCookies(),
    ],
  } satisfies BetterAuthOptions;
}

export function createAuth(env: AuthEnv) {
  return betterAuth(authOptions(env));
}

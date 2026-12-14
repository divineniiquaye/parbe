/*
 * Fails fast in production when the sign-in secret or the admin origin is missing (review RV-04 S7).
 * Without the secret Better Auth falls back to its public default, and anyone could sign a session
 * with it. The check throws when lib/auth.ts loads in a production server, so the first request fails
 * loudly. It is skipped in the build phase (`next build` collects page data with no secrets set) and
 * outside production (local dev and the auth CLI).
 */

export const REQUIRED_AUTH_ENV = ["BETTER_AUTH_SECRET", "BETTER_AUTH_URL"] as const;

type Env = Readonly<Record<string, string | undefined>>;

export function missingAuthEnv(env: Env): string[] {
  return REQUIRED_AUTH_ENV.filter((key) => !env[key]);
}

export function assertAuthEnv(env: Env): void {
  if (env.NODE_ENV !== "production") return;
  if (env.NEXT_PHASE === "phase-production-build") return;
  const missing = missingAuthEnv(env);
  if (missing.length > 0) {
    throw new Error(
      `Missing auth environment: ${missing.join(", ")}. Set these for this deployment.`,
    );
  }
}

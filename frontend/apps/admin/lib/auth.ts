import { betterAuth } from "better-auth";

import { authOptions } from "@parbe/auth";

import { assertAuthEnv } from "./auth-env";

/*
 * Better Auth for the admin app, the single auth host. Identity lives in the public schema. The API
 * verifies the EdDSA JWTs this issues against the JWKS at /api/auth/jwks; it never trusts a role or
 * org from the token. `emailVerified` rides in the token so the API can refuse invitations for an
 * unverified email.
 *
 * The auth CLI loads this file outside Next, so it imports nothing server-only and uses a relative
 * import for the env check (the CLI does not resolve the `@/` alias).
 */

// Fails the first production load when the secret or origin is missing. Skipped in the build phase.
assertAuthEnv(process.env);

export const auth = betterAuth(authOptions(process.env));

export type Session = typeof auth.$Infer.Session;

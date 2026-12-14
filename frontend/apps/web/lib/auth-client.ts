"use client";

import { emailOTPClient } from "better-auth/client/plugins";
import { createAuthClient } from "better-auth/react";

/*
 * The browser's auth client. Every call stays on this origin (`/api/auth/*`), which the server proxies
 * to the auth host, so the session cookie is set for the whole domain and no CORS is needed.
 */
export const authClient = createAuthClient({
  plugins: [emailOTPClient()],
});

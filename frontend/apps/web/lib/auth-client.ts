"use client";

import { emailOTPClient, phoneNumberClient } from "better-auth/client/plugins";
import { createAuthClient } from "better-auth/react";

/*
 * The browser's auth client. Every call stays on this origin (`/api/auth/*`), which the server
 * proxies to the auth host, so the session cookie is set for `.ebaarhomes.com` and no CORS is needed
 * (development-plan §13.3). Used by the guest auth pages (EB-17).
 */
export const authClient = createAuthClient({
  plugins: [emailOTPClient(), phoneNumberClient()],
});

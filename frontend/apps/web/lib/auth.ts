import "server-only";
import { createAuth } from "@superhost/auth";

/*
 * The same Better Auth configuration the admin host runs, built server-side only for
 * `auth.api.getSession` and `auth.api.getToken` (development-plan §13.3). No handler is mounted
 * here: the website's `/api/auth/*` route is a same-origin proxy to the admin host.
 */
export const auth = createAuth(process.env);

export type Session = typeof auth.$Infer.Session;

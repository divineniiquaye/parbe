import "server-only";
import { createAuth } from "@parbe/auth";

/*
 * The same Better Auth configuration the admin app runs, built server-side only for
 * `auth.api.getSession` and `auth.api.getToken`. No handler is mounted here: the web app's
 * `/api/auth/*` route is a same-origin proxy to the auth host.
 */
export const auth = createAuth(process.env);

export type Session = typeof auth.$Infer.Session;

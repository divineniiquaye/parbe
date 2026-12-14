"use server";

import { revalidatePath } from "next/cache";
import { headers } from "next/headers";

import { auth } from "@/lib/auth";
import {
  createSessionAccess,
  revokeAllOwnSessions,
  revokeOwnSession,
  type SessionsResult,
} from "@superhost/auth";

/*
 * Your sessions (SEC-01, data-model.md §9.1). The browser sends a session id from the list, never a
 * token. The own-session check and the current-session rule live in `@superhost/auth`, shared with
 * the web account, so both apps behave the same.
 */

export async function signOutSessionAction(sessionId: string): Promise<SessionsResult> {
  const result = await revokeOwnSession(createSessionAccess(auth, await headers()), sessionId);
  if (result.ok) revalidatePath("/settings");
  return result;
}

export async function signOutEverywhereAction(): Promise<SessionsResult> {
  return revokeAllOwnSessions(createSessionAccess(auth, await headers()));
}

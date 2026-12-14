"use server";

import { revalidatePath } from "next/cache";
import { headers } from "next/headers";

import {
  createSessionAccess,
  revokeAllOwnSessions,
  revokeOwnSession,
  type SessionsResult,
} from "@parbe/auth";

import { auth } from "../../lib/auth";

/*
 * Your sessions. The browser sends a session id from the list, never a
 * token. The check that the session is the caller's own, and that the current session is never
 * revoked one by one, is in `@parbe/auth`, so both apps behave the same.
 */

export async function signOutSessionAction(sessionId: string): Promise<SessionsResult> {
  const result = await revokeOwnSession(createSessionAccess(auth, await headers()), sessionId);
  if (result.ok) revalidatePath("/account");
  return result;
}

export async function signOutEverywhereAction(): Promise<SessionsResult> {
  return revokeAllOwnSessions(createSessionAccess(auth, await headers()));
}

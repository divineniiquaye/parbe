import "server-only";
import { headers } from "next/headers";

import { ApiError, guestApi, type RequestOptions } from "../../lib/api";
import { auth } from "../../lib/auth";

/*
 * The server side of the feature's server actions (api.md §32.6 to §32.8). An action runs here with
 * the guest's own token, and the API scopes every row and subscription to that guest. A signed-out
 * caller, or a token the API refuses, gets an error the action returns: the bell polls on pages the
 * guest is reading, so a poll never redirects them away.
 */

export class SignedOutError extends Error {
  constructor() {
    super("signed out");
    this.name = "SignedOutError";
  }
}

export async function guestCall<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const token = await auth.api.getToken({ headers: await headers() }).catch(() => null);
  if (!token?.token) throw new SignedOutError();
  return guestApi<T>(path, { ...options, redirectOn401: false });
}

const SIGNED_OUT = "Sign in again to see your notifications.";
const GENERIC = "Something went wrong. Try again.";

export function failureMessage(error: unknown): string {
  if (error instanceof SignedOutError) return SIGNED_OUT;
  if (error instanceof ApiError) {
    if (error.status === 401) return SIGNED_OUT;
    if (error.status >= 400 && error.status < 500 && error.message) return error.message;
  }
  return GENERIC;
}

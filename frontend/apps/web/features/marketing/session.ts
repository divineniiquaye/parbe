import "server-only";
import { headers } from "next/headers";

import { auth } from "../../lib/auth";

/*
 * The signed-in guest, read server-side for the site nav (design-tokens.md §6). `headers()` is
 * called outside the try so a static render still bails out to dynamic; only an auth or database
 * failure degrades to the signed-out button.
 */

export interface NavSession {
  name: string;
  email: string;
}

export async function navSession(): Promise<NavSession | null> {
  const requestHeaders = await headers();
  try {
    const session = await auth.api.getSession({ headers: requestHeaders });
    if (!session) return null;
    return { name: session.user.name ?? "", email: session.user.email ?? "" };
  } catch {
    return null;
  }
}

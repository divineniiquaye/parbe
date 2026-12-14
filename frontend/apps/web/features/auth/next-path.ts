/*
 * The path a protected link asked for, returned after sign-in. Only a path on this site is accepted:
 * anything absolute, protocol-relative, backslash or control character goes to the account page, and
 * the auth pages themselves are never a destination. `?next=` can never become an open redirect.
 */

export const DEFAULT_NEXT = "/account";

export function safeNextPath(raw: string | string[] | null | undefined): string {
  const value = (Array.isArray(raw) ? raw[0] : raw)?.trim();
  if (!value || value.length > 512) return DEFAULT_NEXT;
  if (!value.startsWith("/")) return DEFAULT_NEXT;
  if (value.startsWith("//") || value.includes("\\")) return DEFAULT_NEXT;
  for (const character of value) {
    const code = character.codePointAt(0) ?? 0;
    if (code < 0x20 || code === 0x7f) return DEFAULT_NEXT;
  }
  const pathname = value.split(/[?#]/)[0] ?? value;
  if (pathname.startsWith("/sign-") || pathname.startsWith("/verify")) return DEFAULT_NEXT;
  return value;
}

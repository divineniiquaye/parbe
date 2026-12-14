/*
 * The path a protected admin deep link asked for, returned after sign-in. Only a path on this site
 * is accepted: anything absolute, protocol-relative, backslash or control character goes to the
 * dashboard, so `?next=` can never become an open redirect.
 */

export const DEFAULT_ADMIN_NEXT = "/dashboard";

export function safeAdminNext(raw: string | null | undefined): string {
  const value = raw?.trim();
  if (!value || value.length > 512) return DEFAULT_ADMIN_NEXT;
  if (!value.startsWith("/")) return DEFAULT_ADMIN_NEXT;
  if (value.startsWith("//") || value.includes("\\")) return DEFAULT_ADMIN_NEXT;
  for (const character of value) {
    const code = character.codePointAt(0) ?? 0;
    if (code < 0x20 || code === 0x7f) return DEFAULT_ADMIN_NEXT;
  }
  return value;
}

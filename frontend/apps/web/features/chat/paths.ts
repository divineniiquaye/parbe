/*
 * Where the widget exists (design-tokens.md §8.6): not on the auth pages or the emailed review
 * link, and its launcher sits above the mobile booking bar on a property page.
 */

const HIDDEN_EXACT = ["/verify", "/forgot-password", "/reviews"] as const;

export function shouldShowChat(pathname: string): boolean {
  if (pathname.startsWith("/sign-")) return false;
  for (const hidden of HIDDEN_EXACT) {
    if (pathname === hidden || pathname.startsWith(`${hidden}/`)) return false;
  }
  return true;
}

export function consumeChatOpenParam(search: string): { open: boolean; search: string } {
  const params = new URLSearchParams(search);
  if (params.get("chat") !== "open") return { open: false, search };
  params.delete("chat");
  const rest = params.toString();
  return { open: true, search: rest ? `?${rest}` : "" };
}

export function isPropertyPage(pathname: string): boolean {
  return /^\/homes\/[^/]+\/?$/.test(pathname);
}

export function launcherOffsetClass(pathname: string): string {
  return isPropertyPage(pathname) ? "bottom-24 lg:bottom-4" : "bottom-4";
}

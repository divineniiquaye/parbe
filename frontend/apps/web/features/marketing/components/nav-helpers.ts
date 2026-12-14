import type { MouseEvent } from "react";

export const NAV_LINK_CLASS =
  "inline-flex min-h-11 items-center font-sans text-body font-medium text-slate underline-offset-4 transition-colors duration-fast ease-out-quart hover:text-ink hover:underline motion-reduce:transition-none";

export function isPathLink(href: string): boolean {
  return href.startsWith("/") && !href.includes("#");
}

export function isCurrentPath(pathname: string, href: string): boolean {
  return isPathLink(href) && (pathname === href || pathname.startsWith(`${href}/`));
}

export function homeAnchorClick(event: MouseEvent<HTMLElement>): void {
  if (window.location.pathname !== "/") return;
  const href = event.currentTarget.getAttribute("href") ?? "";
  if (!href.startsWith("/#")) return;
  const element = document.getElementById(href.slice(2));
  if (!element) return;
  event.preventDefault();
  element.scrollIntoView({ behavior: "smooth", block: "start" });
  window.history.replaceState(null, "", href);
}

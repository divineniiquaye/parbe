import type { UploadEntity } from "@superhost/validation";

/*
 * Pure path and URL rules for uploads (api.md §11, development-plan §6). No env, no server-only
 * imports, so the token broker, the blob cleanup and the tests all share one definition.
 */

export const MAX_PATHNAME_LENGTH = 1024;

export function entityFolder(orgId: string, entityType: UploadEntity, entityId: string): string {
  return `org/${orgId}/${entityType}/${entityId}/`;
}

export function isEntityPathname(pathname: string, folder: string): boolean {
  if (pathname.length > MAX_PATHNAME_LENGTH || !pathname.startsWith(folder)) return false;
  const name = pathname.slice(folder.length);
  return /^[a-z0-9][a-z0-9._-]{0,199}$/i.test(name) && !name.includes("..");
}

export function isStoreUrlFor(url: string, host: string, pathname: string): boolean {
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    return false;
  }
  if (parsed.protocol !== "https:" || parsed.hostname !== host || parsed.port !== "") return false;
  if (parsed.username || parsed.password || parsed.search || parsed.hash) return false;
  let path: string;
  try {
    path = decodeURIComponent(parsed.pathname.slice(1));
  } catch {
    return false;
  }
  return path === pathname;
}

export function isOwnedBlob(input: {
  url: string;
  pathname: string;
  folder: string;
  host: string;
}): boolean {
  return (
    isEntityPathname(input.pathname, input.folder) &&
    isStoreUrlFor(input.url, input.host, input.pathname)
  );
}

export type EntityAccess = "allowed" | "forbidden" | "missing";

export interface DiscardFacts {
  failureStatus: number;
  owned: boolean;
  access: EntityAccess;
  recorded: boolean;
}

export function canDiscardUnrecordedBlob(facts: DiscardFacts): boolean {
  return (
    facts.failureStatus === 400 && facts.owned && facts.access === "allowed" && !facts.recorded
  );
}

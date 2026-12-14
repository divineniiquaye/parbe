export function webBaseUrl(): string | null {
  const raw = process.env.NEXT_PUBLIC_WEB_URL?.trim();
  if (!raw) return null;
  return raw.replace(/\/+$/, "");
}

export function publicHomeUrl(base: string | null, path: string | null): string | null {
  if (!path) return null;
  return base ? `${base}${path}` : path;
}

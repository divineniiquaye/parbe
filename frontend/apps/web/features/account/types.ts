export type UpdateNameResult =
  | { ok: true; name: string }
  | { ok: false; error: string; fields?: Record<string, string> };

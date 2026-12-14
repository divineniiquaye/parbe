/*
 * The bot list of `data-model.md` §10.9.6. The API applies the same list; the web route drops a bot
 * before it makes the server-to-server call at all (`api.md` §27), so crawlers never reach the API.
 * Case-insensitive substring match, exactly as in `backend/.../analytics/ingest.rs`.
 */

export const BOT_PATTERNS = [
  "bot",
  "crawl",
  "spider",
  "slurp",
  "preview",
  "headless",
  "lighthouse",
  "pingdom",
  "monitor",
  "facebookexternalhit",
  "whatsapp",
  "telegram",
  "curl",
  "wget",
  "python",
  "go-http",
  "java/",
  "okhttp",
  "axios",
  "node-fetch",
  "vercel",
] as const;

export function isBotUserAgent(userAgent: string): boolean {
  const ua = userAgent.toLowerCase();
  return BOT_PATTERNS.some((pattern) => ua.includes(pattern));
}

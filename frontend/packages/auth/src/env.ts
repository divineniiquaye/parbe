/*
 * The environment `@superhost/auth` reads (development-plan §13.3). Values come from each app's
 * server environment; nothing here is ever sent to a browser. Names are listed in both apps'
 * `.env.example` files.
 */
export interface AuthEnv {
  readonly [key: string]: string | undefined;
  BETTER_AUTH_URL?: string;
  BETTER_AUTH_SECRET?: string;
  DATABASE_URL?: string;
  AUTH_COOKIE_DOMAIN?: string;
  WEB_ORIGINS?: string;
  AUTH_PROXY_TOKEN?: string;
  INTERNAL_SERVICE_TOKEN?: string;
  SUPERHOST_API_URL?: string;
  APP_ENV?: string;
}

export function listValue(value: string | undefined): string[] {
  return (value ?? "")
    .split(",")
    .map((entry) => entry.trim())
    .filter(Boolean);
}

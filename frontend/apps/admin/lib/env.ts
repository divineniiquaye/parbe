import "server-only";
import { z } from "zod";

/*
 * Server-only environment, validated on first use (never at import time, so
 * `next build` runs without secrets). Errors name the missing keys, never values.
 */

const serverSchema = z.object({
  DATABASE_URL: z.string().min(1),
  BETTER_AUTH_SECRET: z.string().min(32),
  BETTER_AUTH_URL: z.url(),
  SUPERHOST_API_URL: z.url().transform((value) => value.replace(/\/+$/, "")),
  BLOB_READ_WRITE_TOKEN: z.string().min(1),
});

export type ServerEnv = z.infer<typeof serverSchema>;

let cached: ServerEnv | undefined;

export function serverEnv(): ServerEnv {
  if (cached) return cached;
  const parsed = serverSchema.safeParse(process.env);
  if (!parsed.success) {
    const keys = [...new Set(parsed.error.issues.map((issue) => issue.path.join(".")))];
    throw new Error(`Missing or invalid server environment: ${keys.join(", ")}`);
  }
  cached = parsed.data;
  return cached;
}

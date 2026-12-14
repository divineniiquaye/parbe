import "server-only";
import { headers } from "next/headers";
import { redirect } from "next/navigation";
import { cache } from "react";

import { auth } from "@/lib/auth";
import { serverEnv } from "@/lib/env";

/*
 * The only way the admin talks to superhost-api (api.md §0). Server code only: the browser never
 * calls the Rust API. Every request carries a Better Auth JWT; org routes also carry X-Org-Id.
 * A 401 sends the visitor to sign-in.
 */

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: Record<string, unknown> | undefined;
  /** The X-Request-Id sent with the call (OP-01); the same id the API logs. */
  readonly requestId: string | undefined;

  constructor(
    status: number,
    code: string,
    message: string,
    details?: Record<string, unknown>,
    requestId?: string,
  ) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.details = details;
    this.requestId = requestId;
  }
}

export type HttpMethod = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
export type Query = Record<string, string | number | boolean | null | undefined>;

export interface ApiOptions {
  method?: HttpMethod;
  body?: unknown;
  query?: Query;
  orgId?: string;
}

const accessToken = cache(async (): Promise<string> => {
  try {
    const result = await auth.api.getToken({ headers: await headers() });
    return result.token;
  } catch {
    redirect("/sign-in");
  }
});

export async function api<T>(path: string, options: ApiOptions = {}): Promise<T> {
  const token = await accessToken();
  const url = new URL(`${serverEnv().SUPERHOST_API_URL}${path}`);
  for (const [key, value] of Object.entries(options.query ?? {})) {
    if (value === undefined || value === null || value === "") continue;
    url.searchParams.set(key, String(value));
  }

  // One UUID v4 per call: the API echoes it, names it in error details and logs it (OP-01).
  const requestId = crypto.randomUUID();
  const method = options.method ?? "GET";
  const requestHeaders: Record<string, string> = {
    accept: "application/json",
    authorization: `Bearer ${token}`,
    "x-request-id": requestId,
  };
  if (options.orgId) requestHeaders["x-org-id"] = options.orgId;
  if (options.body !== undefined) requestHeaders["content-type"] = "application/json";

  const response = await fetch(url, {
    method,
    headers: requestHeaders,
    body: options.body === undefined ? undefined : JSON.stringify(options.body),
    cache: "no-store",
    signal: AbortSignal.timeout(15_000),
  });

  if (response.status === 401) redirect("/sign-in");
  if (response.status === 204) return undefined as T;

  const payload: unknown = await response.json().catch(() => null);
  if (!response.ok) {
    const envelope = (
      payload as {
        error?: { code?: string; message?: string; details?: Record<string, unknown> };
      } | null
    )?.error;
    const code = envelope?.code ?? "INTERNAL_ERROR";
    // Server log: the id and the outcome only. No path, query, headers or body (AGENTS §7).
    console.error("superhost-api request failed", {
      requestId,
      method,
      status: response.status,
      code,
    });
    throw new ApiError(
      response.status,
      code,
      envelope?.message ?? "Something went wrong. Try again.",
      envelope?.details,
      requestId,
    );
  }
  return payload as T;
}

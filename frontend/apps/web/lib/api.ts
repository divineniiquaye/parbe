import "server-only";
import { headers } from "next/headers";
import { redirect } from "next/navigation";
import { cache } from "react";

import { auth } from "./auth";

/*
 * Server-only access to the Rust API. The browser never calls the API: pages and server actions call
 * `userApi`, which sends the caller's Better Auth JWT as a bearer token. The API verifies the token and
 * the org membership on every request.
 */

const BASE = (process.env.PARBE_API_URL ?? "").trim().replace(/\/+$/, "");

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: Record<string, unknown>;

  constructor(
    status: number,
    code: string,
    message: string,
    details: Record<string, unknown> = {},
  ) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

function apiBase(): string {
  if (!BASE) throw new Error("PARBE_API_URL is not set for the web app.");
  return BASE;
}

export interface RequestOptions {
  method?: "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
  body?: unknown;
  query?: Record<string, string | number | boolean | null | undefined>;
  revalidate?: number;
}

function url(path: string, query: RequestOptions["query"]): URL {
  const target = new URL(`${apiBase()}${path}`);
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value === undefined || value === null || value === "") continue;
    target.searchParams.set(key, String(value));
  }
  return target;
}

async function request<T>(path: string, options: RequestOptions, token?: string): Promise<T> {
  const requestHeaders: Record<string, string> = { accept: "application/json" };
  if (token) requestHeaders.authorization = `Bearer ${token}`;
  if (options.body !== undefined) requestHeaders["content-type"] = "application/json";

  const cached = options.revalidate !== undefined;
  const response = await fetch(url(path, options.query), {
    method: options.method ?? "GET",
    headers: requestHeaders,
    body: options.body === undefined ? undefined : JSON.stringify(options.body),
    cache: cached ? "default" : "no-store",
    next: cached ? { revalidate: options.revalidate } : undefined,
    signal: AbortSignal.timeout(15_000),
  });

  if (response.status === 401) redirect("/sign-in");
  if (response.status === 204) return undefined as T;

  const payload: unknown = await response.json().catch(() => null);
  if (!response.ok) {
    const envelope = (payload as { error?: { code?: string; message?: string } } | null)?.error;
    const raw = (payload as { error?: { details?: unknown } } | null)?.error?.details;
    const details =
      raw !== null && typeof raw === "object" && !Array.isArray(raw)
        ? (raw as Record<string, unknown>)
        : {};
    throw new ApiError(
      response.status,
      envelope?.code ?? "INTERNAL_ERROR",
      envelope?.message ?? "Something went wrong. Try again.",
      details,
    );
  }
  return payload as T;
}

/** Unauthenticated API reads, such as public content. Cached when `revalidate` is set. */
export function publicApi<T>(path: string, options: Omit<RequestOptions, "body"> = {}) {
  return request<T>(path, options);
}

const userToken = cache(async (): Promise<string> => {
  const result = await auth.api.getToken({ headers: await headers() }).catch(() => null);
  if (!result?.token) redirect("/sign-in");
  return result.token;
});

/** Authenticated API calls for the signed-in user. Never cached. */
export async function userApi<T>(path: string, options: RequestOptions = {}) {
  return request<T>(path, { ...options, revalidate: undefined }, await userToken());
}

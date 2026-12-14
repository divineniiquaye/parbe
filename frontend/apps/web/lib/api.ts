import "server-only";
import { headers } from "next/headers";
import { redirect } from "next/navigation";
import { cache } from "react";

import type { PublicExperience } from "@superhost/validation";

import { VISIT_TIMEOUT_MS } from "../features/analytics/limits.ts";
import type { PageViewEvent } from "../features/analytics/visit.ts";
import { auth } from "./auth.ts";
import { webServiceToken } from "./env.ts";

/*
 * Server-only access to superhost-api (api.md §0). The browser never calls the Rust API.
 * `/v1/public/*` needs no token; `/v1/guest/*` carries the caller's Better Auth JWT. The public
 * pages cache for a minute; guest data is never cached.
 */

const BASE = (process.env.SUPERHOST_API_URL ?? "").trim().replace(/\/+$/, "");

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

export function ruleOf(error: ApiError): string {
  const rule = error.details.rule;
  return typeof rule === "string" ? rule : "";
}

function apiBase(): string {
  if (!BASE) throw new Error("SUPERHOST_API_URL is not set for the website.");
  return BASE;
}

export interface RequestOptions {
  method?: "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
  body?: unknown;
  query?: Record<string, string | number | boolean | null | undefined>;
  revalidate?: number;
  redirectOn401?: boolean;
}

function url(path: string, query: RequestOptions["query"]): URL {
  const target = new URL(`${apiBase()}${path}`);
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value === undefined || value === null || value === "") continue;
    target.searchParams.set(key, String(value));
  }
  return target;
}

async function request<T>(
  path: string,
  options: RequestOptions,
  token?: string,
  extraHeaders: Record<string, string> = {},
): Promise<T> {
  const requestHeaders: Record<string, string> = { accept: "application/json", ...extraHeaders };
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

  if (response.status === 401 && options.redirectOn401 !== false) redirect("/sign-in");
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

export function publicApi<T>(path: string, options: Omit<RequestOptions, "method" | "body"> = {}) {
  return request<T>(path, options);
}

export async function publicExperiences(): Promise<PublicExperience[]> {
  const { data } = await publicApi<{ data: PublicExperience[] }>("/v1/public/experiences", {
    revalidate: 60,
  });
  return data;
}

export function publicWrite<T>(path: string, options: RequestOptions) {
  return request<T>(path, options);
}

const guestToken = cache(async (): Promise<string> => {
  const result = await auth.api.getToken({ headers: await headers() }).catch(() => null);
  if (!result?.token) redirect("/sign-in");
  return result.token;
});

export async function guestApi<T>(path: string, options: RequestOptions = {}) {
  return request<T>(path, options, await guestToken());
}

export interface ChatVisitor {
  visitor: string;
  clientHash: string;
  token?: string;
}

export function chatVisitorApi<T>(
  path: string,
  options: RequestOptions,
  visitor: ChatVisitor,
): Promise<T> {
  return request<T>(path, { ...options, redirectOn401: false }, visitor.token, {
    "x-web-service-token": webServiceToken,
    "x-chat-visitor": visitor.visitor,
    "x-chat-client": visitor.clientHash,
  });
}

export async function forwardPageView(event: PageViewEvent): Promise<void> {
  if (!BASE || webServiceToken.length < 32) return;
  await fetch(`${BASE}/v1/web/analytics/page-views`, {
    method: "POST",
    headers: {
      accept: "application/json",
      "content-type": "application/json",
      "x-web-service-token": webServiceToken,
    },
    body: JSON.stringify(event),
    cache: "no-store",
    signal: AbortSignal.timeout(VISIT_TIMEOUT_MS),
  });
}

"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { getOrgContext, orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { canManage } from "@/lib/roles";
import {
  integrationProvider,
  type NotificationLogEntry,
  notificationLogQuery,
  type NotificationSettings,
  notificationSettingsInput,
  type Page,
  type ProviderSetting,
  providerSettingInput,
  providerTestInput,
  type ProviderTestResult,
  type RoutePreview,
  routePreviewInput,
} from "@superhost/validation";

import type { LogFilters } from "./delivery-log";
import { describeProviderError, describeRoutingError } from "./errors";
import { listNotificationLog } from "./queries";
import { canChangeRouting } from "./routing";

/*
 * Integration mutations (api.md §18). The API lets only an owner through and audits each one. The
 * API key travels inside the `payload` form field and nowhere else. Never pass it as a plain
 * argument: Next's development log prints arguments (a FormData prints as `{}`). No result carries
 * it back.
 */

const PAGE = "/settings/integrations";
const UNKNOWN_PROVIDER = "That provider does not exist.";

export async function saveProviderAction(
  provider: string,
  _previous: ActionResult<ProviderSetting> | null,
  formData: FormData,
): Promise<ActionResult<ProviderSetting>> {
  const known = integrationProvider.safeParse(provider);
  if (!known.success) return failure(UNKNOWN_PROVIDER);
  const parsed = providerSettingInput[known.data].safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const setting = await orgApi<ProviderSetting>(`/v1/integrations/${known.data}`, {
      method: "PUT",
      body: parsed.data,
    });
    revalidatePath(PAGE);
    return { ok: true, data: setting };
  } catch (error) {
    return providerFailure(error, "Reload the page to see what was saved.");
  }
}

export async function testProviderAction(
  provider: string,
  _previous: ActionResult<ProviderTestResult> | null,
  formData: FormData,
): Promise<ActionResult<ProviderTestResult>> {
  const known = integrationProvider.safeParse(provider);
  if (!known.success) return failure(UNKNOWN_PROVIDER);
  const parsed = providerTestInput[known.data].safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const result = await orgApi<ProviderTestResult>(`/v1/integrations/${known.data}/test`, {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath(PAGE);
    return { ok: true, data: result };
  } catch (error) {
    return providerFailure(error, "Check the activity list before sending again.");
  }
}

const OWNER_ONLY = "Only an owner can change integrations.";
const READ_ONLY = "Your role cannot read the delivery log.";

export async function saveRoutingAction(
  _previous: ActionResult<NotificationSettings> | null,
  formData: FormData,
): Promise<ActionResult<NotificationSettings>> {
  const context = await getOrgContext();
  if (!canChangeRouting(context.role)) return failure(OWNER_ONLY);
  const parsed = notificationSettingsInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const settings = await orgApi<NotificationSettings>("/v1/notifications/settings", {
      method: "PUT",
      body: parsed.data,
    });
    revalidatePath(PAGE);
    return { ok: true, data: settings };
  } catch (error) {
    return routingFailure(error);
  }
}

export async function checkRouteAction(
  _previous: ActionResult<RoutePreview> | null,
  formData: FormData,
): Promise<ActionResult<RoutePreview>> {
  const context = await getOrgContext();
  if (!canChangeRouting(context.role)) return failure(OWNER_ONLY);
  const parsed = routePreviewInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const preview = await orgApi<RoutePreview>("/v1/notifications/settings/preview", {
      method: "POST",
      body: parsed.data,
    });
    return { ok: true, data: preview };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function loadMoreLogAction(
  filters: LogFilters,
  cursor: string,
): Promise<ActionResult<Page<NotificationLogEntry>>> {
  const context = await getOrgContext();
  if (!canManage(context.role)) return failure(READ_ONLY);
  const parsed = notificationLogQuery.safeParse({ ...filters, cursor });
  if (!parsed.success)
    return failure("That page link is no longer valid. Show the newest messages.");
  try {
    const page = await listNotificationLog(filters, cursor);
    return { ok: true, data: page };
  } catch (error) {
    return actionFailure(error);
  }
}

function routingFailure(error: unknown): ActionResult<never> {
  if (error instanceof ApiError) {
    const message = describeRoutingError(error);
    if (message) return failure(message);
  }
  return actionFailure(error);
}

function providerFailure(error: unknown, afterTimeout: string): ActionResult<never> {
  if (error instanceof ApiError) {
    const message = describeProviderError(error);
    if (message) return failure(message);
  }
  // A provider can take as long as the admin waits for the API, so the outcome may be unknown.
  if (error instanceof Error && error.name === "TimeoutError") {
    return failure(`The API did not answer in time. ${afterTimeout}`);
  }
  return actionFailure(error);
}

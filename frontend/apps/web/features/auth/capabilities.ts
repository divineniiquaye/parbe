import "server-only";
import { publicApi } from "../../lib/api";
import { capabilityFlags, NO_CAPABILITIES } from "./capability-rules";
import type { AuthCapabilities } from "./types";

/*
 * `GET /v1/public/capabilities` (api.md §15) decides which sign-in tabs exist. The call is cached
 * for 30 seconds like the public API's own header, and a failed call means all three are false, so
 * the page never offers a code the API cannot send.
 */

export async function getAuthCapabilities(): Promise<AuthCapabilities> {
  try {
    const body: unknown = await publicApi<unknown>("/v1/public/capabilities", { revalidate: 30 });
    return capabilityFlags(body);
  } catch {
    return NO_CAPABILITIES;
  }
}

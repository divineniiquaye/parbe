import "server-only";
import type { Me } from "@superhost/validation";

import { ApiError, guestApi } from "../../lib/api";

/*
 * The staff flag of `GET /v1/me` (api.md §2): true when the caller has any organisation membership.
 * Pages read it on the server before they send a signed-in person anywhere (UX-04); the browser
 * never decides a destination. An API error that is not a redirect reads as staff, so a staff
 * member is never sent to bookings by mistake: the account page is the landing, and it shows the
 * API's own error. A 401 still redirects through `lib/api.ts`, and that redirect is not caught here.
 */
export async function isStaffMember(): Promise<boolean> {
  try {
    const me = await guestApi<Me>("/v1/me");
    return me.isStaff;
  } catch (error) {
    if (error instanceof ApiError) return true;
    throw error;
  }
}

import { z } from "zod";

import type { CleaningTask } from "./cleaning.ts";
import { isoDate } from "./common.ts";
import type { Ticket } from "./maintenance.ts";
import type { PendingRequest, ReservationSummary } from "./reservations.ts";

/* Dashboard (api.md §12). `date` is the viewer's local "today" in the org timezone. */

/*
 * Check-ins and check-outs are `ReservationSummary`s and the waiting requests are
 * `PendingRequest`s (./reservations.ts); both carry `guestRestriction` (`api.md` §17.1, §22.4), so
 * the dashboard shows the same restriction pill as the stay pages without a second field here.
 */

export const dashboardQuery = z.strictObject({
  date: isoDate.optional(),
});

export interface PendingRequests {
  count: number;
  items: PendingRequest[];
}

export interface Dashboard {
  date: string;
  checkIns: ReservationSummary[];
  checkOuts: ReservationSummary[];
  pendingRequests: PendingRequests;
  cleaningsDue: { count: number; items: CleaningTask[] };
  openTickets: { count: number; urgent: number; items: Ticket[] };
  occupancy: {
    from: string;
    to: string;
    bookedNights: number;
    availableNights: number;
    percent: number;
  } | null;
}

export type DashboardQuery = z.infer<typeof dashboardQuery>;

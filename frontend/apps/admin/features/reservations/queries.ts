import { cache } from "react";

import type { StaffExperience } from "@/features/experiences";
import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type {
  Page,
  Reservation,
  ReservationPayments,
  ReservationReview,
} from "@superhost/validation";

export interface StaffReservation extends Reservation {
  experiences: StaffExperience[];
  experiencesPending: boolean;
}

export interface ReservationFilters {
  propertyId?: string;
  status?: string;
  source?: string;
  requests?: boolean;
  from?: string;
  to?: string;
  cursor?: string;
}

export function listReservations(filters: ReservationFilters): Promise<Page<Reservation>> {
  return orgApi<Page<Reservation>>("/v1/reservations", {
    query: { ...filters, limit: 25 },
  });
}

export type StayLookup =
  | { kind: "found"; stay: StaffReservation }
  | { kind: "missing" }
  | { kind: "forbidden" };

export const lookupReservation = cache(async (id: string): Promise<StayLookup> => {
  try {
    return { kind: "found", stay: await orgApi<StaffReservation>(`/v1/reservations/${id}`) };
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return { kind: "missing" };
    if (error instanceof ApiError && error.status === 403) return { kind: "forbidden" };
    throw error;
  }
});

export type PaymentsLookup =
  | { kind: "found"; payments: ReservationPayments }
  | { kind: "forbidden" };

export async function lookupReservationPayments(id: string): Promise<PaymentsLookup> {
  try {
    return {
      kind: "found",
      payments: await orgApi<ReservationPayments>(`/v1/reservations/${id}/payments`),
    };
  } catch (error) {
    if (error instanceof ApiError && error.status === 403) return { kind: "forbidden" };
    throw error;
  }
}

export function lookupReservationReview(id: string): Promise<ReservationReview> {
  return orgApi<ReservationReview>(`/v1/reservations/${id}/review`);
}

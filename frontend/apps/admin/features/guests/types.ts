import type {
  CalendarSource,
  CancelActor,
  GuestRestrictionKind,
  PaymentStatus,
  ReservationStatus,
} from "@superhost/validation";

/*
 * The staff guest views (api.md §22.1), exactly as the Rust DTOs serialize them (camelCase). The
 * validation package owns the request bodies; these are read shapes only.
 */

export type GuestKind = "registered" | "contact";

export type GuestLikelihoodLevel = "high" | "medium" | "low";

export type GuestStatusFilter = "active" | "restricted";

export type GuestSort = "last_seen" | "bookings" | "spend";

export interface GuestRestrictionSummary {
  id: string;
  kind: GuestRestrictionKind;
  untilOn: string | null;
}

export interface GuestLikelihoodSummary {
  score: number;
  level: GuestLikelihoodLevel;
}

export interface GuestBase {
  id: string;
  kind: GuestKind;
  name: string;
  email: string | null;
  emailVerified: boolean;
  phone: string | null;
  phoneVerified: boolean;
  bookings: number;
  completedStays: number;
  upcoming: number;
  lastStayOn: string | null;
  firstSeenAt: string;
  lastSeenAt: string;
  restriction: GuestRestrictionSummary | null;
}

export interface GuestSummary extends GuestBase {
  likelihood: GuestLikelihoodSummary;
}

export interface GuestReservation {
  id: string;
  bookingRef: string | null;
  propertyId: string;
  propertyName: string;
  source: CalendarSource;
  status: ReservationStatus;
  checkIn: string;
  checkOut: string;
  totalMinor: number | null;
  currency: string | null;
  paymentStatus: PaymentStatus;
  cancelledBy: CancelActor | null;
}

export interface GuestStats {
  nights: number;
  cancellations: { byGuest: number; byStaff: number; expired: number };
  paidSpend: MoneyAmount[];
  refunded: MoneyAmount[];
  ratingsGiven: { count: number; average: number | null };
  favouriteProperty: { id: string; name: string; stays: number } | null;
}

export interface MoneyAmount {
  currency: string;
  amountMinor: number;
}

export interface LikelihoodReason {
  code: string;
  points: number;
  text: string;
}

export interface GuestLikelihoodDetail {
  score: number;
  level: GuestLikelihoodLevel;
  estimate: boolean;
  reasons: LikelihoodReason[];
}

export interface Restriction {
  id: string;
  kind: GuestRestrictionKind;
  untilOn: string | null;
  reason: string;
  active: boolean;
  createdBy: UserRef;
  createdAt: string;
  liftedAt: string | null;
  liftedBy: UserRef | null;
  liftReason: string | null;
}

export interface UserRef {
  userId: string;
  name: string;
}

export interface ConversationRef {
  id: string;
  status: "open" | "closed";
  lastMessageAt: string;
}

export interface GuestDetail extends GuestBase {
  stats: GuestStats;
  likelihood: GuestLikelihoodDetail;
  reservations: GuestReservation[];
  restrictions: Restriction[];
  conversations: ConversationRef[];
}

export interface AffectedBooking {
  id: string;
  bookingRef: string | null;
  checkIn: string;
  status: ReservationStatus;
}

export interface RestrictionCreated {
  restriction: Restriction;
  affectedBookings: AffectedBooking[];
}

export type GuestLookup =
  | { kind: "found"; guest: GuestDetail }
  | { kind: "missing" }
  | { kind: "forbidden" };

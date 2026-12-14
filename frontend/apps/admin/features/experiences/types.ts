/*
 * Bookable experiences (data-model.md §11, api.md §31). The validation package has no experience
 * types yet, so the admin keeps the wire shapes it reads here, exactly as the Rust DTOs serialize
 * them (camelCase).
 */

export type PricingMode = "fixed" | "dynamic";

export type QuoteStatus = "fixed" | "pending" | "quoted" | "declined";

export interface Experience {
  id: string;
  title: string;
  summary: string;
  pricingMode: PricingMode;
  priceMinor: number | null;
  currency: string;
  imageUrl: string | null;
  position: number;
  active: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface StaffExperience {
  id: string;
  title: string;
  pricingMode: PricingMode;
  priceMinor: number | null;
  currency: string;
  note: string | null;
  status: QuoteStatus;
  quotedBy: string | null;
  quotedAt: string | null;
}

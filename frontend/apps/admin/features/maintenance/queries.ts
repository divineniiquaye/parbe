import { cache } from "react";

import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type { Member, Page, Ticket, TicketDetail } from "@superhost/validation";

export interface TicketFilters {
  status?: string;
  priority?: string;
  propertyId?: string;
  assignee?: string;
  open?: boolean;
  cursor?: string;
}

export function listTickets(filters: TicketFilters): Promise<Page<Ticket>> {
  return orgApi<Page<Ticket>>("/v1/maintenance-tickets", {
    query: { ...filters, open: filters.open ? true : undefined, limit: 25 },
  });
}

export const getTicket = cache(async (id: string): Promise<TicketDetail | null> => {
  try {
    return await orgApi<TicketDetail>(`/v1/maintenance-tickets/${id}`);
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return null;
    throw error;
  }
});

export async function listMembers(): Promise<Member[]> {
  const page = await orgApi<{ data: Member[] }>("/v1/org/members");
  return page.data;
}

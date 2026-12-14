import "server-only";
import { orgApi } from "@/lib/org";
import type { ContactMessagePage, ContactMessageStatus } from "@superhost/validation";

export async function listMessages(status?: ContactMessageStatus): Promise<ContactMessagePage> {
  const query = status ? `?status=${status}` : "";
  return orgApi<ContactMessagePage>(`/v1/contact-messages${query}`);
}

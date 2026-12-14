import { orgApi } from "@/lib/org";
import type { Invitation, Member } from "@superhost/validation";

export async function listMembers(): Promise<Member[]> {
  const page = await orgApi<{ data: Member[] }>("/v1/org/members");
  return page.data;
}

export async function listInvitations(): Promise<Invitation[]> {
  const page = await orgApi<{ data: Invitation[] }>("/v1/org/invitations");
  return page.data;
}

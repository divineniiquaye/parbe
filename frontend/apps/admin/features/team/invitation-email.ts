import type { InvitationEmailStatus } from "@superhost/validation";

/*
 * What the team screen says about an invitation delivery (api.md §3). The invitation is saved
 * whatever happened to the message, and only `sent` or `queued` may read as sent. Email and SMS
 * share the status values; the channel only changes the noun.
 */

export type DeliveryChannel = "email" | "sms";

function noun(channel: DeliveryChannel): string {
  return channel === "sms" ? "Text" : "Email";
}

export function deliveryStatusLabel(
  status: InvitationEmailStatus,
  channel: DeliveryChannel = "email",
): string {
  if (status === "sent" || status === "queued") return "Invite sent";
  if (status === "skipped") return `${noun(channel)} not sent — log mode`;
  return `${noun(channel)} not sent — sending failed`;
}

export function emailStatusLabel(status: InvitationEmailStatus): string {
  return deliveryStatusLabel(status, "email");
}

export function invitedNote(
  status: InvitationEmailStatus | undefined,
  contact: string,
  role: string,
  channel: DeliveryChannel = "email",
): string {
  const join =
    channel === "sms"
      ? `sign in with this number; they join as ${role} when they do.`
      : `sign up with this email; they join as ${role} when they do.`;
  if (status === "sent" || status === "queued") {
    return `${deliveryStatusLabel(status, channel)} to ${contact}. Ask them to ${join}`;
  }
  const saved = `Invitation saved for ${contact}. Ask them to ${join}`;
  return status ? `${deliveryStatusLabel(status, channel)}. ${saved}` : saved;
}

export interface ResendFailure {
  status: number;
  details?: Record<string, unknown>;
}

export function describeResendError({ status, details }: ResendFailure): string | null {
  if (status === 429) {
    const seconds = details?.retryAfterSeconds;
    const count = typeof seconds === "number" ? Math.max(1, Math.ceil(seconds / 60)) : 0;
    const wait = count === 0 ? "later" : `in ${count} ${count === 1 ? "minute" : "minutes"}`;
    return `This invitation was sent three times this hour. Try again ${wait}.`;
  }
  if (status === 422 && details?.rule === "invitation_not_pending") {
    return "Only a pending invitation can be sent again.";
  }
  return null;
}

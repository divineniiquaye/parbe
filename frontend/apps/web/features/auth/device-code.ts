/*
 * The sign-in code for a new device (SEC-02). The auth host names the channel and a masked recipient
 * and never sends the code back. Plain functions, so the browser form and its tests share them.
 */

export interface CodeStep {
  channel: "email" | "sms";
  maskedTo: string;
  expiresInSeconds: number;
}

const FIVE_MINUTES = 300;

export function codeStepFrom(value: unknown, requireFlag: boolean): CodeStep | null {
  if (typeof value !== "object" || value === null) return null;
  const record = value as Record<string, unknown>;
  if (requireFlag && record.codeRequired !== true) return null;
  const channel = record.channel;
  if (channel !== "email" && channel !== "sms") return null;
  if (typeof record.maskedTo !== "string") return null;
  const seconds =
    typeof record.expiresInSeconds === "number" ? record.expiresInSeconds : FIVE_MINUTES;
  return { channel, maskedTo: record.maskedTo, expiresInSeconds: seconds };
}

/*
 * The sign-in code for a new device (SEC-02). The server names the channel and a masked recipient
 * and never sends the code back. These helpers read those answers; they are plain functions, so the
 * server actions and the client form share them.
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

export function deviceCodeMessage(body: unknown): string | null {
  if (typeof body !== "object" || body === null) return null;
  const { code, message } = body as { code?: unknown; message?: unknown };
  return typeof code === "string" && code.startsWith("CODE_") && typeof message === "string"
    ? message
    : null;
}

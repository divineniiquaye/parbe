import type { ChatTicket } from "@superhost/validation";

import type { ChatConnectionMode, ChatWatchTarget, StaffChatServerFrame } from "./types.ts";

/*
 * The admin's copy of the chat socket client (apps never import each other, AGENTS.md §2.8). It is
 * the one direct browser-to-API connection the portal may open: a push-only staff socket whose URL
 * comes from a server action's ticket response. The ticket travels in the first frame, never in the
 * URL; every write still goes through a server action.
 *
 * The client is dependency-free and clock-injected, so api.md §24.3's reconnect rules and the frame
 * cap are tested under `node --test` without a browser. Staff sockets watch at most one conversation
 * at a time; a `watch` replaces the previous one and `unwatch` stops message delivery.
 */

export const MAX_FRAME_BYTES = 4096;
export const POLLING_RETRY_MS = 5 * 60 * 1000;
export const FAILURES_BEFORE_POLLING = 2;

export const RECONNECT_DELAYS_MS = [1000, 2000, 5000, 10000, 30000] as const;

export function backoffDelay(failures: number): number {
  const index = Math.min(Math.max(failures, 1), RECONNECT_DELAYS_MS.length) - 1;
  return RECONNECT_DELAYS_MS[index] ?? 30000;
}

const ENCODER = new TextEncoder();

export function frameBytes(frame: string): number {
  return ENCODER.encode(frame).byteLength;
}

export function frameFits(frame: string): boolean {
  return frameBytes(frame) <= MAX_FRAME_BYTES;
}

export type ChatCloseAction = "reconnect" | "refresh-ticket" | "backoff" | "poll";

export function closeAction(code: number): ChatCloseAction {
  if (code === 4000) return "reconnect";
  if (code === 4400 || code === 4401 || code === 4403) return "refresh-ticket";
  if (code === 1000) return "poll";
  return "backoff";
}

export interface ChatSocket {
  send(data: string): void;
  close(code?: number, reason?: string): void;
  onOpen(handler: () => void): void;
  onMessage(handler: (data: string) => void): void;
  onClose(handler: (code: number) => void): void;
  onError(handler: () => void): void;
}

export interface ChatSocketClock {
  schedule(callback: () => void, ms: number): unknown;
  cancel(handle: unknown): void;
}

export interface ChatSocketClientOptions {
  requestTicket: () => Promise<ChatTicket | null>;
  createSocket: (url: string) => ChatSocket;
  getWatch: () => ChatWatchTarget | null;
  onFrame: (frame: StaffChatServerFrame) => void;
  onMode: (mode: ChatConnectionMode) => void;
  clock?: ChatSocketClock;
}

const DEFAULT_CLOCK: ChatSocketClock = {
  schedule: (callback, ms) => setTimeout(callback, ms),
  cancel: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseServerFrame(raw: string): StaffChatServerFrame | null {
  if (!frameFits(raw)) return null;
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!isRecord(value) || typeof value.type !== "string") return null;
  switch (value.type) {
    case "ready":
    case "message":
    case "conversation":
    case "summary":
    case "pong":
    case "error":
      return value as unknown as StaffChatServerFrame;
    default:
      return null;
  }
}

export class ChatSocketClient {
  private readonly options: ChatSocketClientOptions;
  private readonly clock: ChatSocketClock;
  private socket: ChatSocket | null = null;
  private timer: unknown = null;
  private stopped = true;
  private generation = 0;
  private failures = 0;
  private refreshedTicket = false;
  private mode: ChatConnectionMode | null = null;
  private ready = false;
  private watchTarget: ChatWatchTarget | null = null;

  constructor(options: ChatSocketClientOptions) {
    this.options = options;
    this.clock = options.clock ?? DEFAULT_CLOCK;
  }

  start(): void {
    if (!this.stopped) return;
    this.stopped = false;
    this.failures = 0;
    this.refreshedTicket = false;
    void this.connect();
  }

  stop(): void {
    this.stopped = true;
    this.generation += 1;
    this.ready = false;
    this.clearTimer();
    const socket = this.socket;
    this.socket = null;
    try {
      socket?.close(1000, "client closed");
    } catch {
      // A socket that never opened may refuse a close; nothing to clean up.
    }
  }

  watch(conversationId: string, afterSeq: number): void {
    this.watchTarget = { conversationId, afterSeq };
    if (this.ready) this.send({ type: "watch", conversationId, afterSeq });
  }

  unwatch(): void {
    this.watchTarget = null;
    if (this.ready) this.send({ type: "unwatch" });
  }

  send(payload: Record<string, unknown>): boolean {
    if (!this.socket) return false;
    let text: string;
    try {
      text = JSON.stringify(payload);
    } catch {
      return false;
    }
    if (!frameFits(text)) return false;
    try {
      this.socket.send(text);
      return true;
    } catch {
      return false;
    }
  }

  private setMode(mode: ChatConnectionMode): void {
    if (this.mode === mode) return;
    this.mode = mode;
    this.options.onMode(mode);
  }

  private clearTimer(): void {
    if (this.timer !== null) {
      this.clock.cancel(this.timer);
      this.timer = null;
    }
  }

  private scheduleConnect(ms: number, resetFailures: boolean): void {
    this.clearTimer();
    this.timer = this.clock.schedule(() => {
      this.timer = null;
      if (this.stopped) return;
      if (resetFailures) {
        this.failures = 0;
        this.refreshedTicket = false;
      }
      void this.connect();
    }, ms);
  }

  private async connect(): Promise<void> {
    if (this.stopped) return;
    const generation = ++this.generation;
    this.ready = false;
    this.setMode("connecting");

    let ticket: ChatTicket | null;
    try {
      ticket = await this.options.requestTicket();
    } catch {
      ticket = null;
    }
    if (this.stopped || generation !== this.generation) return;
    if (!ticket || ticket.ticket.length === 0 || ticket.socketUrl.length === 0) {
      this.fail();
      return;
    }
    const current = ticket;

    let socket: ChatSocket;
    try {
      socket = this.options.createSocket(current.socketUrl);
    } catch {
      this.fail();
      return;
    }
    this.socket = socket;
    socket.onOpen(() => {
      if (this.stopped || this.socket !== socket) return;
      // The ticket is in the first frame; nothing is ever appended to the socket URL.
      this.send({ type: "auth", ticket: current.ticket });
    });
    socket.onMessage((data) => {
      if (this.stopped || this.socket !== socket) return;
      this.handleFrame(data);
    });
    socket.onClose((code) => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.ready = false;
      this.handleClose(code);
    });
    socket.onError(() => {
      // A close event follows every error; the close code decides what happens next.
    });
  }

  private handleFrame(raw: string): void {
    const frame = parseServerFrame(raw);
    if (!frame) return;
    if (frame.type === "ready") {
      this.failures = 0;
      this.refreshedTicket = false;
      this.ready = true;
      this.setMode("live");
      // Ask for the current target's sequence again: messages may have arrived while reconnecting.
      const target = this.options.getWatch();
      this.watchTarget = target;
      if (target) {
        this.send({
          type: "watch",
          conversationId: target.conversationId,
          afterSeq: target.afterSeq,
        });
      }
    }
    this.options.onFrame(frame);
  }

  private fail(): void {
    this.failures += 1;
    if (this.failures >= FAILURES_BEFORE_POLLING) {
      this.setMode("polling");
      this.scheduleConnect(POLLING_RETRY_MS, true);
      return;
    }
    this.setMode("connecting");
    this.scheduleConnect(backoffDelay(this.failures), false);
  }

  private handleClose(code: number): void {
    const action = closeAction(code);
    if (action === "poll") {
      this.setMode("polling");
      return;
    }
    if (action === "reconnect") {
      this.failures = 0;
      this.refreshedTicket = false;
      this.setMode("connecting");
      this.scheduleConnect(0, false);
      return;
    }
    if (action === "refresh-ticket") {
      if (!this.refreshedTicket) {
        this.refreshedTicket = true;
        this.setMode("connecting");
        this.scheduleConnect(0, false);
        return;
      }
      this.fail();
      return;
    }
    this.fail();
  }
}

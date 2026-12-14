import assert from "node:assert/strict";
import { test } from "node:test";

import {
  backoffDelay,
  type ChatSocket,
  ChatSocketClient,
  type ChatSocketClock,
  closeAction,
  frameFits,
  parseServerFrame,
} from "./socket.ts";
import type { ChatConnectionMode, ChatWatchTarget, StaffChatServerFrame } from "./types.ts";

/*
 * api.md §24: the ticket goes in the first frame only; a frame over 4 096 bytes is never sent;
 * backoff is 1, 2, 5, 10, 30 s; two failures switch to polling for five minutes; 4000 resumes at
 * once and 4400/4401/4403 fetch one new ticket. A staff socket watches one conversation, a new
 * `watch` replaces it and `unwatch` stops delivery. Negative cases first.
 */

class FakeSocket implements ChatSocket {
  readonly sent: string[] = [];
  readonly closeCalls: { code?: number; reason?: string }[] = [];
  private openHandler: (() => void) | null = null;
  private messageHandler: ((data: string) => void) | null = null;
  private closeHandler: ((code: number) => void) | null = null;
  private errorHandler: (() => void) | null = null;

  send(data: string): void {
    this.sent.push(data);
  }

  close(code?: number, reason?: string): void {
    this.closeCalls.push({ code, reason });
  }

  onOpen(handler: () => void): void {
    this.openHandler = handler;
  }

  onMessage(handler: (data: string) => void): void {
    this.messageHandler = handler;
  }

  onClose(handler: (code: number) => void): void {
    this.closeHandler = handler;
  }

  onError(handler: () => void): void {
    this.errorHandler = handler;
  }

  open(): void {
    this.openHandler?.();
  }

  message(data: string): void {
    this.messageHandler?.(data);
  }

  closeFromServer(code: number): void {
    this.closeHandler?.(code);
  }

  error(): void {
    this.errorHandler?.();
  }
}

interface Task {
  at: number;
  callback: () => void;
  cancelled: boolean;
}

class FakeClock implements ChatSocketClock {
  time = 0;
  readonly tasks: Task[] = [];

  schedule(callback: () => void, ms: number): unknown {
    const task: Task = { at: this.time + ms, callback, cancelled: false };
    this.tasks.push(task);
    return task;
  }

  cancel(handle: unknown): void {
    (handle as Task).cancelled = true;
  }

  async advance(ms: number): Promise<void> {
    this.time += ms;
    const due = this.tasks
      .filter((task) => !task.cancelled && task.at <= this.time)
      .toSorted((left, right) => left.at - right.at)[0];
    if (!due) return;
    this.tasks.splice(this.tasks.indexOf(due), 1);
    due.callback();
    await flush();
    await this.advance(0);
  }
}

const flush = () => new Promise<void>((resolve) => setImmediate(resolve));

const TICKET = "T".repeat(43);
const SOCKET_URL = "wss://api.ebaarhomes.com/v1/chat/socket";
const CONVERSATION = "00000000-0000-4000-8000-000000000019";
const READY = JSON.stringify({
  type: "ready",
  role: "staff",
  heartbeatSeconds: 25,
  maxLifetimeSeconds: 270,
});

function harness() {
  const clock = new FakeClock();
  const urls: string[] = [];
  const sockets: FakeSocket[] = [];
  const modes: ChatConnectionMode[] = [];
  const frames: StaffChatServerFrame[] = [];
  let tickets = 0;
  let target: ChatWatchTarget | null = null;

  const client = new ChatSocketClient({
    requestTicket: async () => {
      tickets += 1;
      return { ticket: TICKET, socketUrl: SOCKET_URL, expiresAt: "2026-12-02T12:01:00Z" };
    },
    createSocket: (url) => {
      urls.push(url);
      const socket = new FakeSocket();
      sockets.push(socket);
      return socket;
    },
    getWatch: () => target,
    onFrame: (frame) => frames.push(frame),
    onMode: (mode) => modes.push(mode),
    clock,
  });

  return {
    client,
    clock,
    urls,
    sockets,
    modes,
    frames,
    ticketCount: () => tickets,
    setTarget(next: ChatWatchTarget | null) {
      target = next;
    },
    async start() {
      client.start();
      await flush();
    },
    async advance(ms: number) {
      await clock.advance(ms);
    },
  };
}

test("the ticket is sent in the first frame, never in the socket URL", async () => {
  const run = harness();
  await run.start();

  assert.deepEqual(run.urls, [SOCKET_URL]);
  assert.equal(run.urls[0]?.includes(TICKET), false);

  const socket = run.sockets[0];
  assert.ok(socket);
  assert.equal(socket.sent.length, 0);

  socket.open();
  assert.deepEqual(JSON.parse(socket.sent[0] ?? "{}"), { type: "auth", ticket: TICKET });
  assert.equal(socket.sent[0]?.includes(SOCKET_URL), false);
});

test("a frame larger than 4096 bytes is never sent", async () => {
  const run = harness();
  await run.start();
  const socket = run.sockets[0];
  assert.ok(socket);
  socket.open();

  assert.equal(run.client.send({ type: "ping", note: "x".repeat(5000) }), false);
  assert.equal(socket.sent.length, 1);
  assert.equal(run.client.send({ type: "ping" }), true);
  assert.equal(socket.sent.length, 2);

  assert.equal(frameFits("x".repeat(4096)), true);
  assert.equal(frameFits("x".repeat(4097)), false);
  assert.equal(frameFits("é".repeat(2049)), false);
});

test("ready switches to live and watches the open conversation with its last sequence", async () => {
  const run = harness();
  run.setTarget({ conversationId: CONVERSATION, afterSeq: 7 });
  await run.start();
  const socket = run.sockets[0];
  assert.ok(socket);
  socket.open();

  socket.message(READY);

  assert.equal(run.modes.at(-1), "live");
  assert.deepEqual(JSON.parse(socket.sent.at(-1) ?? "{}"), {
    type: "watch",
    conversationId: CONVERSATION,
    afterSeq: 7,
  });
});

test("a new watch replaces the old one and unwatch stops delivery", async () => {
  const run = harness();
  await run.start();
  const socket = run.sockets[0];
  assert.ok(socket);
  socket.open();
  socket.message(READY);

  run.client.watch(CONVERSATION, 3);
  assert.deepEqual(JSON.parse(socket.sent.at(-1) ?? "{}"), {
    type: "watch",
    conversationId: CONVERSATION,
    afterSeq: 3,
  });

  const other = "00000000-0000-4000-8000-000000000020";
  run.setTarget({ conversationId: other, afterSeq: 9 });
  run.client.watch(other, 9);
  assert.deepEqual(JSON.parse(socket.sent.at(-1) ?? "{}"), {
    type: "watch",
    conversationId: other,
    afterSeq: 9,
  });

  run.client.unwatch();
  assert.deepEqual(JSON.parse(socket.sent.at(-1) ?? "{}"), { type: "unwatch" });
});

test("a reconnected socket watches again with the freshest sequence", async () => {
  const run = harness();
  run.setTarget({ conversationId: CONVERSATION, afterSeq: 2 });
  await run.start();
  const first = run.sockets[0];
  assert.ok(first);
  first.open();
  first.message(READY);

  run.setTarget({ conversationId: CONVERSATION, afterSeq: 11 });
  first.closeFromServer(4000);
  await run.advance(0);

  const second = run.sockets[1];
  assert.ok(second);
  second.open();
  second.message(READY);

  assert.deepEqual(JSON.parse(second.sent.at(-1) ?? "{}"), {
    type: "watch",
    conversationId: CONVERSATION,
    afterSeq: 11,
  });
});

test("backoff is 1, 2, 5, 10 and 30 seconds, capped at 30", () => {
  assert.deepEqual(
    [1, 2, 3, 4, 5, 6, 20].map((failures) => backoffDelay(failures)),
    [1000, 2000, 5000, 10000, 30000, 30000, 30000],
  );
});

test("close 4000 reconnects at once with a new ticket", async () => {
  const run = harness();
  await run.start();
  const socket = run.sockets[0];
  assert.ok(socket);
  socket.open();
  socket.closeFromServer(4000);

  await run.advance(0);

  assert.equal(run.ticketCount(), 2);
  assert.equal(run.sockets.length, 2);
  assert.deepEqual(run.urls, [SOCKET_URL, SOCKET_URL]);
});

test("close 4400, 4401 and 4403 fetch exactly one new ticket", async () => {
  await Promise.all(
    [4400, 4401, 4403].map(async (code) => {
      const run = harness();
      await run.start();
      assert.equal(run.ticketCount(), 1);
      const socket = run.sockets[0];
      assert.ok(socket);
      socket.open();
      socket.closeFromServer(code);

      await run.advance(0);

      assert.equal(run.ticketCount(), 2, `close ${code} requests a second ticket`);
      assert.equal(run.sockets.length, 2);

      const retried = run.sockets[1];
      assert.ok(retried);
      retried.open();
      retried.closeFromServer(code);
      await run.advance(0);
      // A second auth failure is a failure, not another fresh-ticket loop.
      assert.equal(run.ticketCount(), 2);
    }),
  );
});

test("two consecutive failures switch to polling for five minutes", async () => {
  const run = harness();
  await run.start();
  const first = run.sockets[0];
  assert.ok(first);
  first.closeFromServer(1006);

  await run.advance(1000);
  assert.equal(run.ticketCount(), 2);
  const second = run.sockets[1];
  assert.ok(second);
  second.closeFromServer(1006);

  assert.equal(run.modes.at(-1), "polling");

  await run.advance(4 * 60 * 1000);
  assert.equal(run.ticketCount(), 2, "no socket attempt during the polling window");

  await run.advance(60 * 1000);
  assert.equal(run.ticketCount(), 3);
  assert.equal(run.sockets.length, 3);
});

test("malformed and unknown frames are ignored", async () => {
  const run = harness();
  await run.start();
  const socket = run.sockets[0];
  assert.ok(socket);
  socket.open();

  socket.message("not json");
  socket.message(JSON.stringify({ type: "nope" }));
  socket.message(JSON.stringify({ type: "ping", pad: "x".repeat(5000) }));

  assert.equal(run.frames.length, 0);
  assert.equal(parseServerFrame("not json"), null);
  assert.equal(parseServerFrame(JSON.stringify({ type: "nope" })), null);
});

test("close codes map to reconnect, refresh, polling and backoff", () => {
  assert.equal(closeAction(4000), "reconnect");
  assert.equal(closeAction(4400), "refresh-ticket");
  assert.equal(closeAction(4401), "refresh-ticket");
  assert.equal(closeAction(4403), "refresh-ticket");
  assert.equal(closeAction(1000), "poll");
  assert.equal(closeAction(1006), "backoff");
  assert.equal(closeAction(4429), "backoff");
});

test("a summary frame reaches the inbox and the pill's event payload stays numbers", async () => {
  const run = harness();
  await run.start();
  const socket = run.sockets[0];
  assert.ok(socket);
  socket.open();
  socket.message(JSON.stringify({ type: "summary", waiting: 3, open: 7 }));

  const summary = run.frames.at(-1);
  assert.equal(summary?.type, "summary");
  assert.deepEqual(summary, { type: "summary", waiting: 3, open: 7 });
});

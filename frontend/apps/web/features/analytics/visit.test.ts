import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { VISIT_BODY_LIMIT_BYTES, VISIT_PATH_MAX, VISIT_TIMEOUT_MS } from "./limits.ts";
import { handleVisit, type PageViewEvent } from "./visit.ts";

/*
 * api.md §27, data-model.md §10.9.6. Negative first: GPC/DNT, bots, a body over 1 KiB and an
 * unknown key get 204 with no upstream call; a failed or timed-out API never changes the 204; the
 * forwarded body carries the derived IP, user agent, country and a token-free path.
 */

const HERE = dirname(fileURLToPath(import.meta.url));
const ENDPOINT = "https://ebaarhomes.com/api/visit";
const DESKTOP_UA =
  "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

function visitRequest(body: unknown, headers: Record<string, string> = {}): Request {
  return new Request(ENDPOINT, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "user-agent": DESKTOP_UA,
      "x-forwarded-for": "203.0.113.9, 10.0.0.1",
      "x-vercel-ip-country": "gh",
      ...headers,
    },
    body: typeof body === "string" ? body : JSON.stringify(body),
  });
}

async function run(request: Request, forward?: (event: PageViewEvent) => Promise<unknown>) {
  const events: PageViewEvent[] = [];
  const response = await handleVisit(request, {
    forward:
      forward ??
      ((event) => {
        events.push(event);
        return Promise.resolve();
      }),
  });
  return { response, events };
}

test("a valid beacon forwards exactly one event with the derived fields", async () => {
  const { response, events } = await run(
    visitRequest({ path: "/about", referrer: "https://google.com/search?q=ebaar" }),
  );

  assert.equal(response.status, 204);
  assert.equal(await response.text(), "");
  assert.deepEqual(events, [
    {
      path: "/about",
      referrer: "https://google.com/search?q=ebaar",
      ip: "203.0.113.9",
      userAgent: DESKTOP_UA,
      country: "GH",
      gpc: false,
    },
  ]);
});

test("Sec-GPC: 1 or DNT: 1 drops the event before any upstream call", async () => {
  const gpc = await run(visitRequest({ path: "/" }, { "sec-gpc": "1" }));
  const dnt = await run(visitRequest({ path: "/" }, { dnt: "1" }));
  for (const { response, events } of [gpc, dnt]) {
    assert.equal(response.status, 204);
    assert.equal(events.length, 0);
  }
});

test("a bot user agent or an empty one drops the event", async () => {
  const agents = ["Googlebot/2.1 (+http://www.google.com/bot.html)", "HeadlessChrome/124", ""];
  const results = await Promise.all(
    agents.map((userAgent) => run(visitRequest({ path: "/" }, { "user-agent": userAgent }))),
  );
  for (const [index, { response, events }] of results.entries()) {
    assert.equal(response.status, 204, agents[index]);
    assert.equal(events.length, 0, agents[index]);
  }
});

test("a body over 1 KiB drops the event, declared or streamed", async () => {
  const oversized = JSON.stringify({ path: "/", referrer: "x".repeat(VISIT_BODY_LIMIT_BYTES) });
  const bytes = new TextEncoder().encode(oversized).byteLength;
  assert.ok(bytes > VISIT_BODY_LIMIT_BYTES);

  const declared = visitRequest(oversized, { "content-length": String(bytes) });
  assert.equal(declared.headers.get("content-length"), String(bytes));
  assert.equal((await run(declared)).events.length, 0);

  // A request that hides its size is stopped by the reader's own cap.
  const streamed = visitRequest(oversized);
  assert.equal(streamed.headers.get("content-length"), null);
  assert.equal((await run(streamed)).events.length, 0);
});

test("an unknown key, malformed JSON or a missing path drops the event", async () => {
  const bodies: unknown[] = [
    { path: "/", referrer: "", extra: true },
    { path: "/", query: "?x=1" },
    "{",
    "[]",
    { referrer: "" },
    { path: 42 },
    { path: "/", referrer: 7 },
  ];
  const results = await Promise.all(bodies.map((body) => run(visitRequest(body))));
  for (const [index, { response, events }] of results.entries()) {
    assert.equal(response.status, 204);
    assert.equal(events.length, 0, JSON.stringify(bodies[index]));
  }
});

test("the route always answers 204 when the API fails or times out", async () => {
  assert.equal(VISIT_TIMEOUT_MS, 2_000);
  const failures = [
    new Error("upstream down"),
    new DOMException("The operation was aborted due to timeout", "TimeoutError"),
  ];
  const results = await Promise.all(
    failures.map((failure) =>
      run(visitRequest({ path: "/" }), () => {
        return Promise.reject(failure);
      }),
    ),
  );
  for (const { response, events } of results) {
    assert.equal(response.status, 204);
    assert.equal(events.length, 0);
  }
});

test("a review token or booking ref never reaches the API", async () => {
  const token = "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0UvW";
  const { response, events } = await run(visitRequest({ path: `/reviews/${token}?x=1` }));
  assert.equal(response.status, 204);
  assert.equal(events[0]?.path, "/reviews");
  assert.equal(JSON.stringify(events).includes(token), false);

  const booking = await run(visitRequest({ path: "/bookings/EB-7K3Q9P" }));
  assert.equal(booking.events[0]?.path, "/bookings");
});

test("a garbage-length path or referrer is capped before the API validates it", async () => {
  const longReferrer = `https://example.com/${"a".repeat(900)}`;
  const { events } = await run(visitRequest({ path: "/", referrer: longReferrer }));
  assert.equal(events[0]?.referrer.length, 500);

  const longPath = await run(visitRequest({ path: `/${"a".repeat(VISIT_PATH_MAX + 50)}` }));
  assert.equal(longPath.events[0]?.path, "/other");
});

test("the response never sets a cookie", async () => {
  const { response } = await run(visitRequest({ path: "/" }));
  assert.equal(response.headers.get("set-cookie"), null);
});

test("only text/plain or application/json beacon bodies are accepted", async () => {
  const form = visitRequest("path=%2F", { "content-type": "application/x-www-form-urlencoded" });
  assert.equal((await run(form)).events.length, 0);

  const plain = visitRequest('{"path":"/about","referrer":""}', { "content-type": "text/plain" });
  assert.equal((await run(plain)).events.length, 1);
});

test("the route, the forwarder and the layout are wired as api.md §27 says", () => {
  const route = readFileSync(resolve(HERE, "../../app/api/visit/route.ts"), "utf8");
  assert.match(route, /handleVisit\(request, \{ forward: forwardPageView \}\)/);

  const api = readFileSync(resolve(HERE, "../../lib/api.ts"), "utf8");
  assert.match(api, /"x-web-service-token": webServiceToken/);
  assert.match(api, /AbortSignal\.timeout\(VISIT_TIMEOUT_MS\)/);
  assert.doesNotMatch(api, /console\./);

  const layout = readFileSync(resolve(HERE, "../../app/(site)/layout.tsx"), "utf8");
  assert.match(layout, /<VisitBeacon \/>/);
});

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
  isReviewPath,
  proxyDecision,
  REVIEW_MATCHER,
  REVIEW_REFERRER_POLICY,
} from "./proxy-rules.ts";

/*
 * AGENTS.md §7 (review link carve-out), design-tokens.md §8.7: `/reviews/*` never needs a session
 * and its responses send no referrer. This is the node test of the proxy's matcher and header.
 */

const HERE = dirname(fileURLToPath(import.meta.url));

test("the proxy matcher covers the review link and its nested paths", () => {
  assert.equal(REVIEW_MATCHER, "/reviews/:path*");
  assert.equal(isReviewPath("/reviews"), true);
  assert.equal(isReviewPath(`/reviews/${"a".repeat(43)}`), true);
  assert.equal(isReviewPath("/reviews/abc/extra"), true);
  assert.equal(isReviewPath("/reviews-page"), false);
  assert.equal(isReviewPath("/homes/osu-garden-flat"), false);
});

test("review paths bypass the cookie gate and carry Referrer-Policy: no-referrer", () => {
  const tokenPath = `/reviews/${"a".repeat(43)}`;
  const unsigned = proxyDecision(tokenPath, false);
  assert.deepEqual(unsigned, {
    type: "pass",
    headers: { "Referrer-Policy": "no-referrer" },
  });
  assert.equal(REVIEW_REFERRER_POLICY, "no-referrer");

  // Even a signed-in visitor gets the no-referrer header on the review link.
  assert.deepEqual(proxyDecision(tokenPath, true), unsigned);
});

test("the signed-in pages keep their redirect and send no review header", () => {
  assert.deepEqual(proxyDecision("/bookings/EB-1", false), { type: "sign-in" });
  assert.deepEqual(proxyDecision("/account", false), { type: "sign-in" });
  assert.deepEqual(proxyDecision("/homes/osu-garden-flat/book", false), { type: "sign-in" });
  assert.deepEqual(proxyDecision("/bookings/EB-1", true), { type: "pass", headers: {} });
});

test("proxy.ts installs the review matcher and the decision's headers", () => {
  const source = readFileSync(resolve(HERE, "../../proxy.ts"), "utf8");
  // Next.js requires the matcher to be a static string; REVIEW_MATCHER documents the same value.
  assert.match(source, /matcher:\s*\[\s*"\/reviews\/:path\*"/);
  assert.match(source, /NextResponse\.next\(\{ headers: decision\.headers \}\)/);
});

test("the review page is noindex, has no canonical, and logs nothing", () => {
  const page = readFileSync(resolve(HERE, "../../app/(site)/reviews/[token]/page.tsx"), "utf8");
  assert.match(page, /robots:\s*\{ index: false, follow: false \}/);
  assert.doesNotMatch(page, /alternates\s*:/);
  assert.doesNotMatch(page, /console\./);
});

import assert from "node:assert/strict";
import { test } from "node:test";

import { RELEASE_TIMEOUT_MS, releaseWithin } from "./sign-out.ts";

/*
 * Sign-out never waits on OneSignal (providers.md §11.5). The browser's opt-out and the revoke run
 * together and are bounded: a hung, throwing or rejecting call costs at most the bound, and sign-out
 * goes on either way. The negative cases come first.
 */

const ID = "0b0b1d8e-2f3a-4c5d-9e8f-7a6b5c4d3e2f";
const NEVER = () => new Promise<never>(() => undefined);
const SHORT = 40;
const SLACK_MS = 1_000;

test("the bound is about three seconds", () => {
  assert.equal(RELEASE_TIMEOUT_MS, 3_000);
});

test("a hung opt-out does not block sign-out: the release resolves at the bound", async () => {
  const started = Date.now();
  let revokedId: string | null = null;
  await releaseWithin(
    {
      subscriptionId: ID,
      optOut: NEVER,
      revoke: async (id) => {
        revokedId = id;
      },
    },
    SHORT,
  );
  assert.ok(Date.now() - started < SLACK_MS, "resolved at the bound, not on the SDK");
  assert.equal(revokedId, ID, "the best-effort revoke still ran");
});

test("sign-out after a hung opt-out completes within the bound", async () => {
  const started = Date.now();
  await releaseWithin({ subscriptionId: ID, optOut: NEVER, revoke: async () => undefined }, SHORT);
  // Stand-in for `authClient.signOut()`, which the components call right after the release.
  const signedOut = await Promise.resolve(true);
  assert.equal(signedOut, true);
  assert.ok(Date.now() - started < SLACK_MS);
});

test("a throwing or rejecting opt-out still lets sign-out go on", async () => {
  let revoked = 0;
  await releaseWithin(
    {
      subscriptionId: ID,
      optOut: () => {
        throw new Error("sdk");
      },
      revoke: async () => {
        revoked += 1;
      },
    },
    SHORT,
  );
  await releaseWithin(
    {
      subscriptionId: ID,
      optOut: async () => {
        throw new Error("sdk");
      },
      revoke: async () => {
        revoked += 1;
      },
    },
    SHORT,
  );
  assert.equal(revoked, 2, "the revoke still ran after each failed opt-out");
});

test("a hung revoke is bounded too", async () => {
  const started = Date.now();
  let optedOut = false;
  await releaseWithin(
    {
      subscriptionId: ID,
      optOut: async () => {
        optedOut = true;
      },
      revoke: NEVER,
    },
    SHORT,
  );
  assert.equal(optedOut, true);
  assert.ok(Date.now() - started < SLACK_MS);
});

test("without a subscription id there is no revoke, and the opt-out still runs", async () => {
  let optedOut = false;
  let revokes = 0;
  await releaseWithin(
    {
      subscriptionId: null,
      optOut: async () => {
        optedOut = true;
      },
      revoke: async () => {
        revokes += 1;
      },
    },
    SHORT,
  );
  assert.equal(optedOut, true);
  assert.equal(revokes, 0);
});

test("quick calls finish at once; the bound is not waited out", async () => {
  const started = Date.now();
  await releaseWithin(
    { subscriptionId: ID, optOut: async () => undefined, revoke: async () => undefined },
    RELEASE_TIMEOUT_MS,
  );
  assert.ok(Date.now() - started < SLACK_MS, "the timer is cleared when both calls finish");
});

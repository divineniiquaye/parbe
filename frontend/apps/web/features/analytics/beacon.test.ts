import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
  prefersNoTracking,
  type PrivacyNavigator,
  sendVisitBeacon,
  VISIT_ENDPOINT,
  visitBeaconPayload,
} from "./beacon.ts";
import { VISIT_REFERRER_MAX } from "./limits.ts";

/*
 * api.md §27 and data-model.md §10.9. Negative first: GPC and DNT send nothing at all, the body
 * carries only the normalised path and the referrer, and no cookie or storage API is involved.
 */

const HERE = dirname(fileURLToPath(import.meta.url));

function navigatorWith(calls: Array<{ url: string; data?: BodyInit | null }>): PrivacyNavigator {
  return {
    sendBeacon: (url, data) => {
      calls.push({ url, data });
      return true;
    },
  };
}

test("globalPrivacyControl true and doNotTrack '1' stop the beacon", () => {
  for (const privacy of [{ globalPrivacyControl: true }, { doNotTrack: "1" }]) {
    const calls: Array<{ url: string; data?: BodyInit | null }> = [];
    const navigator = { ...privacy, ...navigatorWith(calls) };
    assert.equal(prefersNoTracking(navigator), true);
    assert.equal(sendVisitBeacon({ pathname: "/about", referrer: "", navigator }), false);
    assert.equal(calls.length, 0);
  }
});

test("doNotTrack '0', a null value and a missing value still send", () => {
  for (const doNotTrack of ["0", null, undefined]) {
    assert.equal(prefersNoTracking({ doNotTrack }), false);
  }
});

test("one beacon goes to /api/visit with only path and referrer", async () => {
  const calls: Array<{ url: string; data?: BodyInit | null }> = [];
  const token = "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0UvW";
  assert.equal(
    sendVisitBeacon({
      pathname: `/reviews/${token}?x=1`,
      referrer: "https://google.com/search?q=ebaar",
      navigator: navigatorWith(calls),
    }),
    true,
  );

  assert.equal(calls.length, 1);
  assert.equal(calls[0]?.url, VISIT_ENDPOINT);
  const data = calls[0]?.data;
  assert.ok(data instanceof Blob);
  assert.equal(data.type, "application/json");

  const body: unknown = JSON.parse(await data.text());
  assert.deepEqual(Object.keys(body as object), ["path", "referrer"]);
  assert.deepEqual(body, { path: "/reviews", referrer: "https://google.com/search?q=ebaar" });
  assert.equal(JSON.stringify(body).includes(token), false);
});

test("a long referrer is trimmed to the API's field limit", () => {
  const referrer = `https://example.com/${"a".repeat(VISIT_REFERRER_MAX + 100)}`;
  const payload: unknown = JSON.parse(visitBeaconPayload("/", referrer));
  assert.equal((payload as { referrer: string }).referrer.length, VISIT_REFERRER_MAX);
});

test("a navigator without sendBeacon sends nothing", () => {
  assert.equal(sendVisitBeacon({ pathname: "/", referrer: "", navigator: {} }), false);
});

test("a throwing sendBeacon never breaks the page", () => {
  const navigator: PrivacyNavigator = {
    sendBeacon: () => {
      throw new Error("blocked");
    },
  };
  assert.equal(sendVisitBeacon({ pathname: "/", referrer: "", navigator }), false);
});

test("the beacon and the route touch no cookie or browser storage", () => {
  for (const file of ["beacon.ts", "path.ts", "visit.ts", "components/visit-beacon.tsx"]) {
    const source = readFileSync(resolve(HERE, file), "utf8");
    assert.doesNotMatch(source, /document\.cookie\s*=|localStorage\.|sessionStorage\./, file);
    assert.doesNotMatch(source, /console\./, file);
  }
});

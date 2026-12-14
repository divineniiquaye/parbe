import assert from "node:assert/strict";
import { test } from "node:test";

import { assertAuthEnv, missingAuthEnv } from "./auth-env.ts";

const complete = {
  BETTER_AUTH_SECRET: "x".repeat(32),
  BETTER_AUTH_URL: "https://admin.example.com",
};

test("production without the secret or the origin fails and names the keys", () => {
  assert.deepEqual(missingAuthEnv({ NODE_ENV: "production" }), [
    "BETTER_AUTH_SECRET",
    "BETTER_AUTH_URL",
  ]);
  assert.throws(
    () => assertAuthEnv({ NODE_ENV: "production", BETTER_AUTH_URL: complete.BETTER_AUTH_URL }),
    /BETTER_AUTH_SECRET/,
  );
  assert.throws(
    () =>
      assertAuthEnv({ NODE_ENV: "production", BETTER_AUTH_SECRET: complete.BETTER_AUTH_SECRET }),
    /BETTER_AUTH_URL/,
  );
});

test("production with both values starts", () => {
  assert.doesNotThrow(() => assertAuthEnv({ NODE_ENV: "production", ...complete }));
});

test("the build phase and non-production runs skip the check", () => {
  assert.doesNotThrow(() =>
    assertAuthEnv({ NODE_ENV: "production", NEXT_PHASE: "phase-production-build" }),
  );
  assert.doesNotThrow(() => assertAuthEnv({ NODE_ENV: "development" }));
  assert.doesNotThrow(() => assertAuthEnv({}));
});

import assert from "node:assert/strict";
import { test } from "node:test";

import { MAX_SERVICE_LENGTH, resolveServicePrefill, SERVICE_SUBJECT } from "./prefill.ts";

/*
 * design-tokens.md §8.5: `?service=<slug>` prefills the contact message, and only a known slug
 * counts. Anything else (an unknown slug, a different subject, an over-long value) is ignored, so
 * the form falls back to its defaults. These are the negative cases; they run first.
 */

const services = [
  { slug: "airport-transfer", title: "Airport pickup and drop-off" },
  { slug: "transport", title: "Private transportation and car rentals" },
] as const;

test("an unknown service slug is ignored", () => {
  assert.equal(resolveServicePrefill({ service: "not-a-service" }, services), null);
  assert.equal(resolveServicePrefill({ service: "" }, services), null);
  assert.equal(resolveServicePrefill({ service: "Airport-Transfer" }, services), null);
  assert.equal(resolveServicePrefill({ service: "airport-transfer " }, services), null);
  assert.equal(resolveServicePrefill({ service: "<script>" }, services), null);
});

test("a service with a different subject is ignored", () => {
  assert.equal(
    resolveServicePrefill({ subject: "Refund request", service: "airport-transfer" }, services),
    null,
  );
  assert.equal(
    resolveServicePrefill(
      { subject: "Corporate or extended stay", service: "transport" },
      services,
    ),
    null,
  );
  assert.equal(resolveServicePrefill({ subject: "", service: "transport" }, services), null);
});

test("an over-long service value is ignored, even when it starts with a real slug", () => {
  assert.equal(
    resolveServicePrefill({ service: "x".repeat(MAX_SERVICE_LENGTH + 1) }, services),
    null,
  );
  assert.equal(
    resolveServicePrefill(
      { service: `airport-transfer${"x".repeat(MAX_SERVICE_LENGTH)}` },
      services,
    ),
    null,
  );
});

test("a known service forces the subject and fills the message template", () => {
  assert.deepEqual(resolveServicePrefill({ service: "airport-transfer" }, services), {
    subject: SERVICE_SUBJECT,
    message: "I would like to ask about: Airport pickup and drop-off.\n\nDates:\nNumber of guests:",
  });
});

test("a known service with the matching subject is accepted", () => {
  assert.deepEqual(
    resolveServicePrefill({ subject: SERVICE_SUBJECT, service: "transport" }, services),
    {
      subject: SERVICE_SUBJECT,
      message:
        "I would like to ask about: Private transportation and car rentals.\n\nDates:\nNumber of guests:",
    },
  );
});

test("the subject constant is the exact contract string", () => {
  assert.equal(SERVICE_SUBJECT, "Guest experiences and services");
});

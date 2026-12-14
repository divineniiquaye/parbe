import assert from "node:assert/strict";
import { test } from "node:test";

import { MAX_AMENITIES } from "@superhost/validation";

import { emptyPropertyValues, formIssue, type PropertyFormValues, toPropertyBody } from "./form.ts";

function values(overrides: Partial<PropertyFormValues> = {}): PropertyFormValues {
  return {
    ...emptyPropertyValues("UTC"),
    name: "Osu Garden Flat",
    amenities: ["wifi", "air_conditioning", "pool"],
    ...overrides,
  };
}

test("amenities stay a list from the picker to the API body", () => {
  const body = toPropertyBody(values());
  assert.deepEqual(body.amenities, ["wifi", "air_conditioning", "pool"]);
});

test("a blank property has no amenities and no secret values", () => {
  const body = toPropertyBody(emptyPropertyValues("UTC"));
  assert.deepEqual(body.amenities, []);
  assert.equal("wifiPassword" in body, false);
  assert.equal("doorCode" in body, false);
});

test("clear sends null for one secret, not the other", () => {
  const body = toPropertyBody(values({ wifiPassword: "sunset", doorCode: "1234" }), {
    wifiPassword: true,
    doorCode: false,
  });
  assert.equal(body.wifiPassword, null);
  assert.equal(body.doorCode, "1234");
});

test("up to the amenity limit is accepted before the API", () => {
  const full = Array.from({ length: MAX_AMENITIES }, (_, index) => `amenity_${index}`);
  assert.equal(formIssue(values({ amenities: full })), null);
});

test("more than the amenity limit is refused before the API", () => {
  const many = Array.from({ length: MAX_AMENITIES + 1 }, (_, index) => `amenity_${index}`);
  assert.deepEqual(formIssue(values({ amenities: many })), {
    field: "amenities",
    message: "Use at most 200 amenities.",
  });
});

test("a space keeps its kind and sends zeroed room counts", () => {
  const body = toPropertyBody(
    values({ kind: "space", bedrooms: "3", bathrooms: "2", halfBathrooms: "1" }),
  );
  assert.equal(body.kind, "space");
  assert.equal(body.bedrooms, 0);
  assert.equal(body.bathrooms, 0);
  assert.equal(body.halfBathrooms, 0);
});

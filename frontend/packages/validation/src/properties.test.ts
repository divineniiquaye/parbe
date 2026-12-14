import assert from "node:assert/strict";
import { test } from "node:test";

import { propertyInput, propertyPatch } from "./properties.ts";

test("PATCH takes null for the two vault secrets; create does not (api.md §0, §4)", () => {
  assert.equal(propertyPatch.safeParse({ wifiPassword: null, doorCode: null }).success, true);
  assert.equal(propertyPatch.safeParse({ wifiPassword: "", doorCode: "" }).success, true);
  assert.equal(propertyPatch.safeParse({}).success, true, "omitted keys stay unchanged");

  assert.equal(propertyInput.safeParse({ name: "Dune", wifiPassword: null }).success, false);
  assert.equal(propertyInput.safeParse({ name: "Dune", doorCode: null }).success, false);
});

test("PATCH vault secrets keep their length limits and types", () => {
  assert.equal(propertyPatch.safeParse({ wifiPassword: "x".repeat(121) }).success, false);
  assert.equal(propertyPatch.safeParse({ doorCode: "x".repeat(41) }).success, false);
  assert.equal(propertyPatch.safeParse({ doorCode: 4821 }).success, false);
});

test("PATCH is still strict about unknown keys", () => {
  assert.equal(propertyPatch.safeParse({ owner: "me" }).success, false);
});

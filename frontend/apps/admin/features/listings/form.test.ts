import assert from "node:assert/strict";
import { test } from "node:test";

import {
  emptyListingValues,
  hasChannelLinks,
  listingFormSchema,
  type ListingFormValues,
  toListingBody,
} from "./form.ts";

function values(overrides: Partial<ListingFormValues> = {}): ListingFormValues {
  return {
    ...emptyListingValues("GHS", "7d1c1f0e-2b0a-4b8e-9c55-1f2e3d4c5b6a"),
    title: "Osu Garden Flat",
    nightlyPrice: "325.50",
    externalUrl: "https://example.com/rooms/1",
    icalImportUrl: "https://example.com/calendar.ics",
    ...overrides,
  };
}

test("every channel but direct has a listing page and a calendar", () => {
  assert.deepEqual((["airbnb", "vrbo", "booking", "direct"] as const).map(hasChannelLinks), [
    true,
    true,
    true,
    false,
  ]);
});

test("a channel listing sends its URLs", () => {
  const body = toListingBody(values(), "create");
  assert.equal(body?.externalUrl, "https://example.com/rooms/1");
  assert.equal(body?.icalImportUrl, "https://example.com/calendar.ics");
});

test("a new direct listing sends no URLs, even ones typed before choosing direct", () => {
  const body = toListingBody(values({ channel: "direct" }), "create");
  assert.ok(body);
  assert.equal("externalUrl" in body, false);
  assert.equal("icalImportUrl" in body, false);
});

test("saving a direct listing clears any stored URLs", () => {
  const body = toListingBody(values({ channel: "direct" }), "edit");
  assert.equal(body?.externalUrl, null);
  assert.equal(body?.icalImportUrl, null);
});

test("a hidden bad URL never blocks a direct listing, but a channel listing refuses it", () => {
  const bad = { externalUrl: "http://example.com", icalImportUrl: "nonsense" };
  assert.equal(listingFormSchema.safeParse(values({ channel: "direct", ...bad })).success, true);
  const refused = listingFormSchema.safeParse(values(bad));
  assert.deepEqual(
    refused.error?.issues.map((issue) => issue.path.join(".")),
    ["externalUrl", "icalImportUrl"],
  );
});

test("a bad URL is still reported while another field is wrong", () => {
  const refused = listingFormSchema.safeParse(
    values({ title: "", externalUrl: "http://example.com" }),
  );
  assert.deepEqual(
    refused.error?.issues.map((issue) => issue.path.join(".")),
    ["title", "externalUrl"],
  );
});

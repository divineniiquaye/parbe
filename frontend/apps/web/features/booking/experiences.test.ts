import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";

import {
  bookingExperiences,
  bookingRequestInput,
  MAX_SELECTED_EXPERIENCES,
  type PublicExperience,
} from "@superhost/validation";

import {
  bookingExperiencePrice,
  experiencesInCurrency,
  fixedExperienceTotal,
  hasPriceOnRequest,
  PRICE_ON_REQUEST,
  requestTotal,
} from "../experiences/index.ts";
import {
  experienceChoices,
  type SelectedExperience,
  selectedExperiences,
  setExperienceNote,
  toggleExperience,
} from "./experiences.ts";

/*
 * The booking picker (design-tokens.md §6; api.md §31.3): a selection of at most eight experiences in
 * the stay's currency, an optional 500-character note on each, and a subtotal that adds only fixed
 * prices. The negative cases come first — a ninth entry, a repeated id and a long note must never be
 * sent.
 */

function row(overrides: Partial<PublicExperience> = {}): PublicExperience {
  return {
    id: randomUUID(),
    title: "Airport pickup and drop-off",
    summary: "A driver to meet you on arrival or take you to your flight.",
    pricingMode: "dynamic",
    priceMinor: null,
    currency: "GHS",
    imageUrl: null,
    ...overrides,
  };
}

function selected(experienceId: string, note = ""): SelectedExperience {
  return { experienceId, note };
}

const BASE_BOOKING = {
  propertySlug: "osu-garden-apartment",
  checkIn: "2026-12-10",
  checkOut: "2026-12-13",
  guestCount: 2,
  guestName: "Ama Mensah",
  idempotencyKey: randomUUID(),
};

test("nine entries are refused before the request leaves the website", () => {
  const entries = Array.from({ length: 9 }, () => ({
    experienceId: randomUUID(),
    note: undefined,
  }));
  const parsed = bookingExperiences.safeParse(entries);
  if (parsed.success) assert.fail("nine entries were accepted");
  assert.equal(parsed.error.issues[0]?.message, "Choose at most eight experiences.");

  const request = bookingRequestInput.safeParse({ ...BASE_BOOKING, experiences: entries });
  assert.equal(request.success, false, "the booking request carries the same limit");
});

test("the same experience twice is refused", () => {
  const experienceId = randomUUID();
  const parsed = bookingExperiences.safeParse([
    { experienceId },
    { experienceId, note: "Terminal 3." },
  ]);
  if (parsed.success) assert.fail("a repeated experience was accepted");
  assert.equal(parsed.error.issues[0]?.message, "Choose each experience once.");
});

test("a note is trimmed, and 501 characters are refused while 500 are kept", () => {
  const experienceId = randomUUID();
  const long = bookingExperiences.safeParse([{ experienceId, note: "x".repeat(501) }]);
  assert.equal(long.success, false);

  const edge = bookingExperiences.safeParse([{ experienceId, note: `  ${"x".repeat(500)}  ` }]);
  if (!edge.success) assert.fail("500 trimmed characters were refused");
  assert.equal(edge.data[0]?.note, "x".repeat(500));

  const trimmed = bookingExperiences.safeParse([
    { experienceId, note: "  Please meet us at Terminal 3.  " },
  ]);
  if (!trimmed.success) assert.fail("a short note was refused");
  assert.equal(trimmed.data[0]?.note, "Please meet us at Terminal 3.");
});

test("an empty note is allowed and an unknown field is not", () => {
  const experienceId = randomUUID();
  assert.equal(bookingExperiences.safeParse([{ experienceId, note: "" }]).success, true);
  const extra = bookingExperiences.safeParse([{ experienceId, note: "", quantity: 2 }]);
  assert.equal(extra.success, false);
});

test("the id must be a UUID", () => {
  assert.equal(bookingExperiences.safeParse([{ experienceId: "airport" }]).success, false);
});

test("the booking request accepts a valid selection", () => {
  const parsed = bookingRequestInput.safeParse({
    ...BASE_BOOKING,
    experiences: [{ experienceId: randomUUID(), note: "Please meet us at Terminal 3." }],
  });
  if (!parsed.success) assert.fail("a valid selection was refused");
  assert.equal(parsed.data.experiences?.length, 1);
});

test("the booking request stays valid with no experiences at all", () => {
  const parsed = bookingRequestInput.safeParse({ ...BASE_BOOKING });
  if (!parsed.success) assert.fail("a booking without extras was refused");
  assert.equal(parsed.data.experiences, undefined);
});

test("ticking stops at eight, and unticking frees the slot", () => {
  const ids = Array.from({ length: 9 }, () => randomUUID());
  let selection: SelectedExperience[] = [];
  for (const id of ids.slice(0, MAX_SELECTED_EXPERIENCES)) {
    selection = toggleExperience(selection, id);
  }
  assert.equal(selection.length, 8);
  assert.deepEqual(
    selection.map((item) => item.experienceId),
    ids.slice(0, 8),
    "the selection keeps the order the guest ticked",
  );

  const refused = toggleExperience(selection, ids[8]!);
  assert.equal(refused.length, 8);
  assert.ok(
    refused.every((item) => item.experienceId !== ids[8]),
    "the ninth is never added",
  );

  const freed = toggleExperience(selection, ids[0]!);
  assert.equal(freed.length, 7);
  const readded = toggleExperience(freed, ids[8]!);
  assert.equal(readded.length, 8);
  assert.equal(readded.at(-1)?.experienceId, ids[8]);
});

test("a note is set only on a ticked experience", () => {
  const [a, b] = [randomUUID(), randomUUID()];
  const selection = [selected(a)];
  const updated = setExperienceNote(selection, a, "Terminal 3.");
  assert.equal(updated[0]?.note, "Terminal 3.");
  assert.deepEqual(setExperienceNote(selection, b, "ignored"), selection);
});

test("the request drops empty notes and trims the rest", () => {
  const [a, b] = [randomUUID(), randomUUID()];
  assert.deepEqual(experienceChoices([selected(a, "  Terminal 3.  "), selected(b, "   ")]), [
    { experienceId: a, note: "Terminal 3." },
    { experienceId: b },
  ]);
});

test("the selected rows keep the catalogue's order", () => {
  const rows = [row(), row(), row()];
  const selection = [selected(rows[2]!.id), selected(rows[0]!.id)];
  assert.deepEqual(
    selectedExperiences(rows, selection).map((experience) => experience.id),
    [rows[0]!.id, rows[2]!.id],
  );
});

test("the subtotal adds fixed prices only, never a dynamic or unreadable one", () => {
  const fixed = row({ pricingMode: "fixed", priceMinor: 25000 });
  const second = row({ pricingMode: "fixed", priceMinor: 10050 });
  const dynamic = row({ pricingMode: "dynamic", priceMinor: null });
  const unknown = row({
    pricingMode: "quote" as PublicExperience["pricingMode"],
    priceMinor: 7000,
  });
  const broken = row({ pricingMode: "fixed", priceMinor: 0 });
  const rows = [fixed, second, dynamic, unknown, broken];

  assert.equal(fixedExperienceTotal(rows, [fixed.id, second.id]), 35050);
  assert.equal(fixedExperienceTotal(rows, [fixed.id, dynamic.id, unknown.id, broken.id]), 25000);
  assert.equal(fixedExperienceTotal(rows, []), 0);
  assert.equal(fixedExperienceTotal(rows, [dynamic.id]), 0);
});

test("the request total is the stay quote plus the selected fixed prices", () => {
  const fixed = row({ pricingMode: "fixed", priceMinor: 25000 });
  const dynamic = row({ pricingMode: "dynamic" });
  assert.equal(requestTotal(120000, [fixed, dynamic], [fixed.id, dynamic.id]), 145000);
  assert.equal(requestTotal(120000, [fixed, dynamic], []), 120000);
});

test("only experiences in the stay's currency are offered", () => {
  const ghs = row({ currency: "GHS" });
  const usd = row({ currency: "USD" });
  assert.deepEqual(
    experiencesInCurrency([ghs, usd], "GHS").map((experience) => experience.id),
    [ghs.id],
  );
  assert.deepEqual(experiencesInCurrency([ghs, usd], "EUR"), []);
});

test("the picker's price is two decimals for fixed and PRICE ON REQUEST otherwise", () => {
  assert.equal(
    bookingExperiencePrice(row({ pricingMode: "fixed", priceMinor: 25000 })),
    "GHS 250.00",
  );
  assert.equal(bookingExperiencePrice(row({ pricingMode: "dynamic" })), PRICE_ON_REQUEST);
  assert.equal(
    bookingExperiencePrice(row({ pricingMode: "fixed", priceMinor: 25000, currency: "ghs" })),
    PRICE_ON_REQUEST,
  );
  assert.equal(
    bookingExperiencePrice(row({ pricingMode: "fixed", priceMinor: Number.NaN })),
    PRICE_ON_REQUEST,
  );
});

test("the on-request sentence appears only when an item has no fixed price", () => {
  assert.equal(hasPriceOnRequest([row({ pricingMode: "fixed", priceMinor: 25000 })]), false);
  assert.equal(hasPriceOnRequest([row({ pricingMode: "dynamic" })]), true);
});

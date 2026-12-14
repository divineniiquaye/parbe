import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { existsSync, statSync } from "node:fs";
import { test } from "node:test";

import type { PublicExperience } from "@superhost/validation";

import { EXPERIENCE_EMPTY_LABEL, EXPERIENCE_ENQUIRY_HREF, experienceCards } from "./experiences.ts";
import { guestServices } from "./services.ts";

/*
 * /experiences is driven by the storefront's public list (api.md §31.1, design-tokens.md §8.3), not
 * by the static catalogue. These tests keep the price and photo rules honest before the page renders
 * them: a fixed item with a usable price says `From <currency> <amount>`, everything else says
 * `PRICE ON REQUEST`, and a row the admin has not photographed gets the brand panel.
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

test("a fixed item with a price reads From <currency> <amount> with two decimals", () => {
  const [card] = experienceCards([row({ pricingMode: "fixed", priceMinor: 25000 })]);
  assert.equal(card?.priceLabel, "From GHS 250.00");
});

test("a fixed price that is not whole cedis keeps its cents", () => {
  const [card] = experienceCards([row({ pricingMode: "fixed", priceMinor: 25550 })]);
  assert.equal(card?.priceLabel, "From GHS 255.50");
});

test("a dynamic item reads PRICE ON REQUEST, even when a price leaks into the row", () => {
  const [card] = experienceCards([row({ pricingMode: "dynamic", priceMinor: 25000 })]);
  assert.equal(card?.priceLabel, "PRICE ON REQUEST");
});

test("an unknown pricing mode is never printed as a price", () => {
  const [card] = experienceCards([
    row({ pricingMode: "quote" as PublicExperience["pricingMode"], priceMinor: 25000 }),
  ]);
  assert.equal(card?.priceLabel, "PRICE ON REQUEST");
});

test("a fixed item without a usable price reads PRICE ON REQUEST", () => {
  for (const priceMinor of [null, 0, -25000, Number.NaN]) {
    const [card] = experienceCards([row({ pricingMode: "fixed", priceMinor })]);
    assert.equal(card?.priceLabel, "PRICE ON REQUEST", `priceMinor ${String(priceMinor)}`);
  }
});

test("a currency that is not three uppercase letters is not printed", () => {
  for (const currency of ["", "ghs", "GHSX", "US"]) {
    const [card] = experienceCards([row({ pricingMode: "fixed", priceMinor: 25000, currency })]);
    assert.equal(card?.priceLabel, "PRICE ON REQUEST", `currency ${JSON.stringify(currency)}`);
  }
});

test("the page shows at most twelve experiences, in the API's own order", () => {
  const rows = Array.from({ length: 13 }, (_, index) =>
    row({ title: `Experience ${String(index + 1).padStart(2, "0")}` }),
  );
  const cards = experienceCards(rows);
  assert.equal(cards.length, 12);
  assert.deepEqual(
    cards.map((card) => card.id),
    rows.slice(0, 12).map((experience) => experience.id),
    "the API already sorts by position, title; the page does not re-sort",
  );
});

test("a row without an image gets the brand panel, named by its title", () => {
  const experience = row({
    title: "Grocery shopping and pre-arrival stocking",
    imageUrl: null,
  });
  const [card] = experienceCards([experience]);
  assert.equal(card?.imageUrl, null);
  assert.equal(card?.alt, "Grocery shopping and pre-arrival stocking");
});

test("a row with an image keeps it, and its alt is the title", () => {
  const [card] = experienceCards([
    row({ title: "Spa and wellness", imageUrl: "/experiences/wellness.webp" }),
  ]);
  assert.equal(card?.imageUrl, "/experiences/wellness.webp");
  assert.equal(card?.alt, "Spa and wellness");
});

test("the six seeded photographs are real files in public/experiences", () => {
  const images = [
    "/experiences/airport.webp",
    "/experiences/transport.webp",
    "/experiences/chef.webp",
    "/experiences/wellness.webp",
    "/experiences/tours.webp",
    "/experiences/celebration.webp",
  ];
  for (const image of images) {
    const file = new URL(`../../public${image}`, import.meta.url);
    assert.ok(existsSync(file), `${image} is in public/`);
    assert.ok(statSync(file).size > 20_000, `${image} is a real photograph`);
    const [card] = experienceCards([row({ imageUrl: image })]);
    assert.equal(card?.imageUrl, image, "the seeded path renders through next/image");
  }
});

test("the page renders API rows the static catalogue does not know about", () => {
  const title = "Private yacht charter";
  const [card] = experienceCards([row({ title, pricingMode: "fixed", priceMinor: 90000 })]);
  assert.equal(card?.title, title);
  assert.equal(card?.priceLabel, "From GHS 900.00");
  assert.ok(
    guestServices.every((service) => service.title !== title),
    "the page is not the static join: an admin row shows up without a code change",
  );
});

test("the static catalogue stays for the contact prefill", () => {
  assert.equal(guestServices.length, 10);
});

test("every card asks through the contact form's experiences subject", () => {
  const cards = experienceCards([row(), row()]);
  for (const card of cards) {
    assert.equal(card.href, "/contact?subject=Guest%20experiences%20and%20services");
    assert.equal(card.href, EXPERIENCE_ENQUIRY_HREF);
  }
});

test("no experiences means no cards and the EXPERIENCES SOON empty state", () => {
  assert.deepEqual(experienceCards([]), []);
  assert.equal(EXPERIENCE_EMPTY_LABEL, "EXPERIENCES SOON");
});

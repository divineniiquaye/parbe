import assert from "node:assert/strict";
import { test } from "node:test";

import {
  emptyExperienceValues,
  experienceBodySchema,
  experienceFormSchema,
  type ExperienceFormValues,
  experienceToValues,
  toExperienceBody,
} from "./form.ts";
import type { Experience } from "./types.ts";

const EXPERIENCE: Experience = {
  id: "e0000000-0000-4000-8000-000000000001",
  title: "Airport pickup and drop-off",
  summary: "A driver to meet you on arrival or take you to your flight.",
  pricingMode: "dynamic",
  priceMinor: null,
  currency: "GHS",
  imageUrl: "/experiences/airport.webp",
  position: 0,
  active: true,
  createdAt: "2026-12-01T09:00:00Z",
  updatedAt: "2026-12-01T09:00:00Z",
};

function values(overrides: Partial<ExperienceFormValues> = {}): ExperienceFormValues {
  return {
    ...emptyExperienceValues("GHS"),
    title: "Airport pickup and drop-off",
    summary: "A driver to meet you on arrival or take you to your flight.",
    price: "450.50",
    ...overrides,
  };
}

function issues(overrides: Partial<ExperienceFormValues> = {}): string[] {
  const result = experienceFormSchema.safeParse(values(overrides));
  return result.success ? [] : result.error.issues.map((issue) => issue.path.join("."));
}

test("a new experience starts fixed, active, at position 0 in the org currency", () => {
  assert.deepEqual(emptyExperienceValues("GHS"), {
    title: "",
    summary: "",
    pricingMode: "fixed",
    price: "",
    currency: "GHS",
    imageUrl: "",
    position: "0",
    active: true,
  });
});

test("a fixed experience keeps its price in minor units", () => {
  const body = toExperienceBody(values(), "create");
  assert.ok(body);
  assert.equal(body.priceMinor, 45050);
  assert.equal(body.pricingMode, "fixed");
  assert.equal(body.title, "Airport pickup and drop-off");
});

test("a fixed experience needs a positive price, not a blank or zero", () => {
  assert.deepEqual(issues({ price: "" }), ["price"]);
  assert.deepEqual(issues({ price: "0" }), ["price"]);
  assert.deepEqual(issues({ price: "12.345" }), ["price"]);
  assert.deepEqual(issues({ price: "450" }), []);
});

test("a dynamic experience ignores a stale price and sends none", () => {
  assert.deepEqual(issues({ pricingMode: "dynamic", price: "nonsense" }), []);
  const body = toExperienceBody(values({ pricingMode: "dynamic", price: "450.50" }), "edit");
  assert.ok(body);
  assert.equal(body.priceMinor, null);
  assert.equal(body.pricingMode, "dynamic");
});

test("title is trimmed and held to 3..120 characters", () => {
  assert.deepEqual(issues({ title: "  A  " }), ["title"]);
  assert.deepEqual(issues({ title: `  ${"x".repeat(120)}  ` }), []);
  assert.deepEqual(issues({ title: "x".repeat(121) }), ["title"]);
  assert.equal(toExperienceBody(values({ title: "  Spa  " }), "create")?.title, "Spa");
});

test("summary is trimmed and held to 3..300 characters", () => {
  assert.deepEqual(issues({ summary: "  A  " }), ["summary"]);
  assert.deepEqual(issues({ summary: "x".repeat(300) }), []);
  assert.deepEqual(issues({ summary: "x".repeat(301) }), ["summary"]);
});

test("currency is exactly three upper-case letters", () => {
  assert.deepEqual(issues({ currency: "ghs" }), ["currency"]);
  assert.deepEqual(issues({ currency: "GH" }), ["currency"]);
  assert.deepEqual(issues({ currency: "GHS" }), []);
});

test("the image is optional but must be an https URL or a site path", () => {
  assert.deepEqual(issues({ imageUrl: "" }), []);
  assert.deepEqual(issues({ imageUrl: "/experiences/airport.webp" }), []);
  assert.deepEqual(issues({ imageUrl: "https://example.com/airport.webp" }), []);
  assert.deepEqual(issues({ imageUrl: "http://example.com/airport.webp" }), ["imageUrl"]);
  assert.deepEqual(issues({ imageUrl: "//example.com/airport.webp" }), ["imageUrl"]);
  assert.deepEqual(issues({ imageUrl: "/experiences/air port.webp" }), ["imageUrl"]);
});

test("position is a whole number 0..999; blank saves 0", () => {
  assert.deepEqual(issues({ position: "999" }), []);
  assert.deepEqual(issues({ position: "1000" }), ["position"]);
  assert.deepEqual(issues({ position: "1.5" }), ["position"]);
  assert.equal(toExperienceBody(values({ position: "" }), "create")?.position, 0);
  assert.equal(toExperienceBody(values({ position: "12" }), "create")?.position, 12);
});

test("a blank image is omitted on create and cleared on edit", () => {
  const created = toExperienceBody(values({ imageUrl: "" }), "create");
  const edited = toExperienceBody(values({ imageUrl: "" }), "edit");
  assert.ok(created);
  assert.ok(edited);
  assert.equal("imageUrl" in created, false);
  assert.equal(edited.imageUrl, null);
});

test("edit loads the stored values and round-trips the price", () => {
  const fixed: Experience = { ...EXPERIENCE, pricingMode: "fixed", priceMinor: 45000 };
  assert.deepEqual(experienceToValues(fixed), {
    title: "Airport pickup and drop-off",
    summary: "A driver to meet you on arrival or take you to your flight.",
    pricingMode: "fixed",
    price: "450.00",
    currency: "GHS",
    imageUrl: "/experiences/airport.webp",
    position: "0",
    active: true,
  });
  assert.equal(toExperienceBody(experienceToValues(fixed), "edit")?.priceMinor, 45000);
});

test("the server action body mirrors the API's fixed/dynamic price rule", () => {
  const fixed = {
    title: "Airport pickup and drop-off",
    summary: "A driver to meet you on arrival or take you to your flight.",
    pricingMode: "fixed" as const,
    priceMinor: null,
    currency: "GHS",
    position: 0,
    active: true,
  };
  assert.equal(experienceBodySchema.safeParse(fixed).success, false);
  assert.equal(experienceBodySchema.safeParse({ ...fixed, priceMinor: 45000 }).success, true);
  assert.equal(experienceBodySchema.safeParse({ ...fixed, pricingMode: "dynamic" }).success, true);
  assert.equal(
    experienceBodySchema.safeParse({ ...fixed, pricingMode: "dynamic", priceMinor: 45000 }).success,
    false,
  );
  assert.equal(
    experienceBodySchema.safeParse({
      ...fixed,
      priceMinor: 45000,
      imageUrl: "http://example.com/x.webp",
    }).success,
    false,
  );
});

import assert from "node:assert/strict";
import { test } from "node:test";

import { pageMetadata } from "./metadata.ts";

/*
 * A page that sets `openGraph` replaces the root layout's object, so it must repeat the shared OG
 * image and a matching Twitter block itself (design-tokens.md §8.1). These tests pin that shape.
 */

const ABOUT = pageMetadata({
  path: "/about",
  title: "About Ebaar Homes — Ebaar Homes",
  description: "Ebaar Homes Limited runs short-let apartments and bookable spaces in Accra.",
});

test("the canonical and og:url are the page path, not the homepage", () => {
  assert.deepEqual(ABOUT.alternates, { canonical: "/about" });
  assert.equal(ABOUT.openGraph?.url, "/about");
});

test("openGraph repeats the shared card and points at the shared image", () => {
  assert.deepEqual(ABOUT.openGraph, {
    type: "website",
    siteName: "Ebaar Homes",
    title: ABOUT.title,
    description: ABOUT.description,
    url: "/about",
    images: [{ url: "/opengraph-image", alt: "Ebaar Homes — Luxury serviced apartments in Accra" }],
  });
});

test("twitter matches the page's title, description and image", () => {
  assert.deepEqual(ABOUT.twitter, {
    card: "summary_large_image",
    title: ABOUT.title,
    description: ABOUT.description,
    images: [{ url: "/opengraph-image", alt: "Ebaar Homes — Luxury serviced apartments in Accra" }],
  });
  assert.equal(ABOUT.twitter?.title, ABOUT.title);
  assert.equal(ABOUT.twitter?.description, ABOUT.description);
});

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  consumeChatOpenParam,
  isPropertyPage,
  launcherOffsetClass,
  shouldShowChat,
} from "./paths.ts";

/* design-tokens.md §8.6: the widget is absent on auth and review pages and lifted on a property. */

test("?chat=open asks for the panel once and is stripped, other parameters kept", () => {
  assert.deepEqual(consumeChatOpenParam("?chat=open"), { open: true, search: "" });
  assert.deepEqual(consumeChatOpenParam("?ref=1&chat=open"), { open: true, search: "?ref=1" });
  assert.deepEqual(consumeChatOpenParam("?chat=open&ref=1"), { open: true, search: "?ref=1" });
});

test("any other chat value, or none, leaves the address alone", () => {
  assert.deepEqual(consumeChatOpenParam("?chat=closed"), { open: false, search: "?chat=closed" });
  assert.deepEqual(consumeChatOpenParam("?chat=OPEN"), { open: false, search: "?chat=OPEN" });
  assert.deepEqual(consumeChatOpenParam(""), { open: false, search: "" });
  assert.deepEqual(consumeChatOpenParam("?ref=1"), { open: false, search: "?ref=1" });
});

test("a second read after the parameter is stripped asks for nothing", () => {
  const first = consumeChatOpenParam("?chat=open");
  assert.equal(consumeChatOpenParam(first.search).open, false);
});

test("the widget is not rendered on auth pages or a review link", () => {
  for (const pathname of [
    "/sign-in",
    "/sign-up",
    "/sign-up/verify",
    "/verify",
    "/verify/",
    "/forgot-password",
    "/reviews",
    "/reviews/abc123",
  ]) {
    assert.equal(shouldShowChat(pathname), false, pathname);
  }
});

test("the widget is rendered elsewhere, including paths that merely start with a hidden word", () => {
  for (const pathname of ["/", "/homes", "/homes/osu-garden-flat", "/contact", "/reviews-page"]) {
    assert.equal(shouldShowChat(pathname), true, pathname);
  }
});

test("only a property page lifts the launcher above the mobile booking bar", () => {
  assert.equal(isPropertyPage("/homes/osu-garden-flat"), true);
  assert.equal(isPropertyPage("/homes/osu-garden-flat/"), true);
  assert.equal(isPropertyPage("/homes"), false);
  assert.equal(isPropertyPage("/homes/osu-garden-flat/book"), false);
  assert.equal(isPropertyPage("/spaces"), false);

  assert.equal(launcherOffsetClass("/homes/osu-garden-flat"), "bottom-24 lg:bottom-4");
  assert.equal(launcherOffsetClass("/"), "bottom-4");
});

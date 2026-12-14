import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

/*
 * The privacy page says exactly what the site does (data-model.md §10, GE-22): the owner's
 * decisions stay (no deposit, only essential sign-in/session and chat cookies, no analytics,
 * advertising or marketing cookies or third-party trackers) and the processing this release adds is
 * named with its retention. No draft marker is rendered.
 */

const HERE = dirname(fileURLToPath(import.meta.url));
const PAGE = resolve(HERE, "../../app/(site)/privacy/page.tsx");

test("the owner's decisions stay in the privacy page", () => {
  const source = readFileSync(PAGE, "utf8");
  assert.doesNotMatch(source, /deposit/i);
  assert.match(source, /essential cookies/);
  assert.match(source, /does not use\s+analytics, advertising or marketing cookies/);
  assert.match(source, /third-party trackers/);
});

test("the visit count, chat, reviews and restrictions are described precisely", () => {
  const source = readFileSync(PAGE, "utf8");
  for (const phrase of [
    "Website Visits",
    "without cookies",
    "deleted after two days",
    "never stored",
    "Global Privacy Control",
    "13 months",
    "Website Chat",
    "24 months",
    "Reviews and Review Requests",
    "Restriction Records",
  ]) {
    assert.ok(source.includes(phrase), phrase);
  }
  assert.match(source, /keep your chat conversation/);
});

test("the outdated collection wording and the draft marker are gone", () => {
  const source = readFileSync(PAGE, "utf8");
  assert.doesNotMatch(source, /Internet Protocol \(IP\) addresses/);
  assert.doesNotMatch(source, /device and browser information/);
  assert.doesNotMatch(source, /May use cookies and similar technologies/);
  assert.doesNotMatch(source, /DRAFT_MARKER|dangerouslySetInnerHTML|<!--\s*Draft/i);
});

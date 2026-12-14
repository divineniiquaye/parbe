import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

/*
 * Source rules for the staff notification surfaces (AGENTS.md §2.8 and §2.9, §7; design-tokens.md §9.6).
 * They read the files, so a later edit that adds a native input, a colour literal, a OneSignal REST
 * call or a browser-side key fails here before it reaches review.
 */

const FEATURE = fileURLToPath(new URL(".", import.meta.url));
const ROUTE = fileURLToPath(new URL("../../app/(app)/notifications/", import.meta.url));
const WORKER = fileURLToPath(new URL("../../public/OneSignalSDKWorker.js", import.meta.url));

function sources(dir: string): Array<{ file: string; text: string }> {
  return readdirSync(dir, { recursive: true, encoding: "utf8" })
    .filter((entry) => /\.(ts|tsx)$/.test(entry) && !entry.endsWith(".test.ts"))
    .map((entry) => join(dir, entry))
    .filter((file) => statSync(file).isFile())
    .map((file) => ({ file, text: readFileSync(file, "utf8") }));
}

const CODE = [...sources(FEATURE), ...sources(ROUTE)];

test("no native select, date, datetime or tel input in the notification surfaces", () => {
  const banned = [/<select\b/, /<input\b[^>]*type=["'{](?:date|datetime-local|tel|month|week)/];
  for (const { file, text } of CODE) {
    for (const pattern of banned) assert.doesNotMatch(text, pattern, file);
  }
});

test("no colour literal, shadow or gradient in the notification surfaces", () => {
  for (const { file, text } of CODE) {
    assert.doesNotMatch(text, /#[0-9a-fA-F]{3,8}\b/, `hex literal in ${file}`);
    assert.doesNotMatch(text, /\bshadow-/, `shadow utility in ${file}`);
    assert.doesNotMatch(text, /\bbg-(?:linear|radial|conic)-|\bbg-gradient/, `gradient in ${file}`);
  }
});

test("the browser never calls OneSignal's REST API and never holds an App API key", () => {
  for (const { file, text } of CODE) {
    assert.doesNotMatch(text, /os_v2_app_/, `app api key in ${file}`);
    assert.doesNotMatch(text, /api\.onesignal\.com|onesignal\.com\/api/, `REST call in ${file}`);
    assert.doesNotMatch(text, /NEXT_PUBLIC_/, `public env read in ${file}`);
  }
});

test("the notification surfaces never name a user id in a request, so the API scopes every row", () => {
  for (const { file, text } of CODE) {
    assert.doesNotMatch(text, /\buserId\b|\buser_id\b/, `user id in ${file}`);
  }
});

test("the service worker is the one line of providers.md §11.5, served from the admin root", () => {
  assert.equal(
    readFileSync(WORKER, "utf8"),
    'importScripts("https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.sw.js");\n',
  );
});

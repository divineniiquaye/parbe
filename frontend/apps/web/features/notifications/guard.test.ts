import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

/*
 * The rules of AGENTS.md §2.8, §2.9, §7 and providers.md §11.5 that a grep can prove, kept as a test
 * so a later edit cannot quietly break them. The scanned files are this feature, the notifications
 * route and the four places that sign a guest out or show the bell. Each rule names what it protects.
 */

const HERE = dirname(fileURLToPath(import.meta.url));
const WEB = resolve(HERE, "../..");

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return walk(path);
    const source = (name.endsWith(".ts") || name.endsWith(".tsx")) && !name.endsWith(".test.ts");
    return source ? [path] : [];
  });
}

const FEATURE_FILES = walk(HERE);
const ROUTE_FILES = walk(join(WEB, "app/(account)/account/notifications"));
const SHELL_FILES = [
  "features/marketing/components/nav.tsx",
  "features/marketing/components/nav-menu.tsx",
  "features/marketing/components/account-menu.tsx",
  "features/account/components/sign-out-button.tsx",
].map((path) => join(WEB, path));
const SCANNED = [...FEATURE_FILES, ...ROUTE_FILES, ...SHELL_FILES];

function read(path: string): string {
  return readFileSync(path, "utf8");
}

function scanned(): Array<[string, string]> {
  return SCANNED.map((path) => [relative(WEB, path), read(path)]);
}

test("the feature and its pages have no native select, date, tel or any other input", () => {
  for (const [file, source] of scanned()) {
    assert.doesNotMatch(source, /<select\b/, file);
    assert.doesNotMatch(source, /<input\b/, file);
    assert.doesNotMatch(source, /type=["'](date|datetime-local|tel|time|month|week)["']/, file);
  }
});

test("no shadows, no hex colours and no browser call to the API or OneSignal's REST API", () => {
  for (const [file, source] of scanned()) {
    assert.doesNotMatch(source, /\bshadow-/, `${file}: shadow utility`);
    assert.doesNotMatch(source, /#[0-9a-fA-F]{3,8}\b/, `${file}: hex literal`);
    assert.doesNotMatch(source, /\bfetch\s*\(/, `${file}: browser fetch`);
    assert.doesNotMatch(source, /api\.onesignal\.com/, `${file}: OneSignal REST`);
    assert.doesNotMatch(source, /NEXT_PUBLIC_|SUPERHOST_API_URL|WEB_SERVICE_TOKEN/, file);
  }
});

test("the browser never calls OneSignal for an account: no login, alias, tag, email, SMS or prompt", () => {
  for (const [file, source] of scanned()) {
    assert.doesNotMatch(source, /OneSignal\.(login|logout)\b/, `${file}: login`);
    assert.doesNotMatch(source, /\b(addAlias|addTag|addEmail|addSms)\b/, `${file}: identity`);
    assert.doesNotMatch(source, /slidedown\s*\.\s*\w+\s*\(/i, `${file}: prompt`);
  }
});

const allowedRoute = (path: string) => path.startsWith("/v1/guest/");

test("a guest reaches only the guest routes", () => {
  for (const [file, source] of scanned()) {
    for (const match of source.matchAll(/["'`](\/v1\/[^"'`\s$]*)/g)) {
      assert.ok(allowedRoute(match[1] ?? ""), `${file} calls ${match[1]}`);
    }
    assert.doesNotMatch(source, /\buserId\b/, `${file}: a user id is never sent`);
  }
});

test("the OneSignal page script is loaded from one place, from the CDN, and only once", () => {
  const loaders = scanned().filter(([, source]) => /from ["']next\/script["']/.test(source));
  assert.deepEqual(
    loaders.map(([file]) => file),
    ["features/notifications/components/onesignal-loader.tsx"],
  );
  const browser = read(join(HERE, "onesignal-browser.ts"));
  assert.match(browser, /https:\/\/cdn\.onesignal\.com\/sdks\/web\/v16\/OneSignalSDK\.page\.js/);
});

test("the service worker is exactly the one importScripts line of providers.md §11.5", () => {
  const worker = read(join(WEB, "public/OneSignalSDKWorker.js"));
  assert.equal(
    worker,
    'importScripts("https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.sw.js");\n',
  );
});

test("signing out releases this browser's push before the session ends", () => {
  for (const file of [
    "features/marketing/components/nav-menu.tsx",
    "features/marketing/components/account-menu.tsx",
    "features/account/components/sign-out-button.tsx",
  ]) {
    const source = read(join(WEB, file));
    const release = source.indexOf("releaseBrowserPushForSignOut()");
    const end = source.indexOf("authClient.signOut()");
    assert.ok(release > 0, `${file} releases push`);
    assert.ok(release < end, `${file} releases push before signing out`);
  }
});

test("the bell is mounted only inside the signed-in branch of the nav", () => {
  const nav = read(join(WEB, "features/marketing/components/nav.tsx"));
  assert.match(nav, /session \? <NotificationBell/);
});

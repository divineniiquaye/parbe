import assert from "node:assert/strict";
import { test } from "node:test";

import {
  canDiscardUnrecordedBlob,
  type DiscardFacts,
  entityFolder,
  isEntityPathname,
  isOwnedBlob,
  isStoreUrlFor,
} from "./paths.ts";

const ORG = "11111111-2222-4333-8444-555555555555";
const OTHER_ORG = "99999999-2222-4333-8444-555555555555";
const PROPERTY = "aaaaaaaa-2222-4333-8444-555555555555";
const OTHER_PROPERTY = "bbbbbbbb-2222-4333-8444-555555555555";
const HOST = "localtest.public.blob.vercel-storage.com";
const FOLDER = entityFolder(ORG, "property", PROPERTY);

test("the folder names the org, entity type and entity", () => {
  assert.equal(FOLDER, `org/${ORG}/property/${PROPERTY}/`);
});

test("a plain file name inside the entity folder is accepted", () => {
  assert.equal(isEntityPathname(`${FOLDER}front-door-a1B2c3.jpg`, FOLDER), true);
  assert.equal(isEntityPathname(`${FOLDER}scan.v2.pdf`, FOLDER), true);
});

test("pathnames outside the folder, traversal and extra segments are refused", () => {
  assert.equal(isEntityPathname(`org/${OTHER_ORG}/property/${PROPERTY}/a.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}../other/a.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}a..b.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}nested/a.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(FOLDER, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}`.slice(0, -1), FOLDER), false);
});

test("characters that change how a URL reads are refused", () => {
  assert.equal(isEntityPathname(`${FOLDER}a?b.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}a%2e%2e.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}a b.jpg`, FOLDER), false);
  assert.equal(isEntityPathname(`${FOLDER}${"a".repeat(201)}.jpg`, FOLDER), false);
});

test("an overlong pathname is refused", () => {
  const long = `${FOLDER}${"a".repeat(1100)}`;
  assert.equal(isEntityPathname(long, FOLDER), false);
});

test("a store URL must be https, on the host, with the exact path and nothing else", () => {
  const pathname = `${FOLDER}front-door-a1B2c3.jpg`;
  const good = `https://${HOST}/${pathname}`;
  assert.equal(isStoreUrlFor(good, HOST, pathname), true);
  assert.equal(isStoreUrlFor(good.replace("https:", "http:"), HOST, pathname), false);
  assert.equal(
    isStoreUrlFor(`https://other.public.blob.vercel-storage.com/${pathname}`, HOST, pathname),
    false,
  );
  assert.equal(isStoreUrlFor(`${good}?download=1`, HOST, pathname), false);
  assert.equal(isStoreUrlFor(`${good}#x`, HOST, pathname), false);
  assert.equal(isStoreUrlFor(`https://${HOST}:8443/${pathname}`, HOST, pathname), false);
  assert.equal(isStoreUrlFor(`https://user:pw@${HOST}/${pathname}`, HOST, pathname), false);
  assert.equal(isStoreUrlFor(`https://${HOST}/${FOLDER}other.jpg`, HOST, pathname), false);
  assert.equal(isStoreUrlFor("not a url", HOST, pathname), false);
});

test("percent-encoded paths are compared decoded", () => {
  const pathname = `${FOLDER}front-door.jpg`;
  assert.equal(
    isStoreUrlFor(
      `https://${HOST}/org/${ORG}/property/${PROPERTY}/front%2Ddoor.jpg`,
      HOST,
      pathname,
    ),
    true,
  );
  assert.equal(isStoreUrlFor(`https://${HOST}/%E0%A4%A`, HOST, pathname), false);
});

test("a blob is owned only inside the granted folder and this store", () => {
  const pathname = `${FOLDER}front-door.jpg`;
  const url = `https://${HOST}/${pathname}`;
  assert.equal(isOwnedBlob({ url, pathname, folder: FOLDER, host: HOST }), true);

  const otherFolder = entityFolder(OTHER_ORG, "property", OTHER_PROPERTY);
  const foreignPath = `${otherFolder}front-door.jpg`;
  assert.equal(
    isOwnedBlob({
      url: `https://${HOST}/${foreignPath}`,
      pathname: foreignPath,
      folder: FOLDER,
      host: HOST,
    }),
    false,
  );
  assert.equal(
    isOwnedBlob({ url: `https://${HOST}/${pathname}`, pathname, folder: otherFolder, host: HOST }),
    false,
  );
  assert.equal(
    isOwnedBlob({
      url: `https://elsewhere.example.com/${pathname}`,
      pathname,
      folder: FOLDER,
      host: HOST,
    }),
    false,
  );
});

const SAFE: DiscardFacts = { failureStatus: 400, owned: true, access: "allowed", recorded: false };

test("an owned, unrecorded blob is discarded only after a 400 from a caller with access", () => {
  assert.equal(canDiscardUnrecordedBlob(SAFE), true);
});

test("a 409 (a record exists) never discards", () => {
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, failureStatus: 409 }), false);
});

test("a 5xx or a gateway error never discards, since the record may have been written", () => {
  for (const failureStatus of [500, 502, 503, 504]) {
    assert.equal(canDiscardUnrecordedBlob({ ...SAFE, failureStatus }), false);
  }
});

test("a 403 or 404 never discards: the caller has no say over this folder", () => {
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, failureStatus: 403 }), false);
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, failureStatus: 404 }), false);
});

test("a blob outside the active org's entity folder, or not on this store, is kept", () => {
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, owned: false }), false);
});

test("a caller who may not add files to the entity keeps the blob, even after a 400", () => {
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, access: "forbidden" }), false);
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, access: "missing" }), false);
});

test("a blob that an upload row already names is kept after any refusal", () => {
  assert.equal(canDiscardUnrecordedBlob({ ...SAFE, recorded: true }), false);
});

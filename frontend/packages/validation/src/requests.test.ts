import assert from "node:assert/strict";
import { test } from "node:test";

import { cleaningStatusInput } from "./cleaning.ts";
import { ticketInput } from "./maintenance.ts";
import { commentInput } from "./maintenance.ts";
import { checklistInput } from "./properties.ts";
import { uploadInput } from "./uploads.ts";

test("an issue status needs a non-empty issueNote", () => {
  assert.equal(cleaningStatusInput.safeParse({ status: "issue" }).success, false);
  assert.equal(cleaningStatusInput.safeParse({ status: "issue", issueNote: "   " }).success, false);
  assert.equal(
    cleaningStatusInput.safeParse({ status: "issue", issueNote: "Hot tub pump broken" }).success,
    true,
  );
  assert.equal(cleaningStatusInput.safeParse({ status: "done" }).success, true);
  assert.equal(cleaningStatusInput.safeParse({ status: "checked_out" }).success, false);
});

test("ticket priority and status use the data-model enums", () => {
  const base = {
    propertyId: "3f2a9c1e-1111-4a2b-8c3d-0123456789ab",
    title: "Dishwasher leaking",
  };
  assert.equal(ticketInput.safeParse({ ...base, priority: "urgent" }).success, true);
  assert.equal(ticketInput.safeParse({ ...base, priority: "critical" }).success, false);
});

test("comments are 1..5000 characters", () => {
  assert.equal(commentInput.safeParse({ body: "" }).success, false);
  assert.equal(commentInput.safeParse({ body: "x".repeat(5000) }).success, true);
  assert.equal(commentInput.safeParse({ body: "x".repeat(5001) }).success, false);
});

const checklistOf = (n: number) => Array.from({ length: n }, (_, i) => ({ label: `Step ${i}` }));

test("checklists hold at most 50 items of 1..200 characters", () => {
  const items = checklistOf;
  assert.equal(checklistInput.safeParse({ items: items(50) }).success, true);
  assert.equal(checklistInput.safeParse({ items: items(51) }).success, false);
  assert.equal(checklistInput.safeParse({ items: [] }).success, true);
  assert.equal(checklistInput.safeParse({ items: [{ label: "" }] }).success, false);
});

test("uploads accept only the allowed content types and size", () => {
  const base = {
    entityType: "property",
    entityId: "3f2a9c1e-1111-4a2b-8c3d-0123456789ab",
    url: "https://abc123.public.blob.vercel-storage.com/org/1/property/2/photo-a1b2.jpg",
    pathname: "org/1/property/2/photo-a1b2.jpg",
    sizeBytes: 482113,
  };
  assert.equal(uploadInput.safeParse({ ...base, contentType: "image/jpeg" }).success, true);
  assert.equal(uploadInput.safeParse({ ...base, contentType: "image/gif" }).success, false);
  assert.equal(
    uploadInput.safeParse({ ...base, contentType: "image/jpeg", sizeBytes: 26_214_401 }).success,
    false,
  );
});

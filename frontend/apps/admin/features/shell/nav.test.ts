import assert from "node:assert/strict";
import { test } from "node:test";

import type { StaffRole } from "../../lib/roles.ts";
import { NAV, navFor } from "./nav.ts";

/*
 * The sidebar (design-tokens.md §8.8, MS-02). Chat is gone: its conversations live under Messages,
 * which holds the waiting badge. Cleaners (C) and maintenance (X) get no Messages entry; support
 * sees it, as it sees the other operator screens (data-model.md §10.8).
 */

const SECTION_8_8_ORDER: readonly string[] = [
  "dashboard",
  "calendar",
  "reservations",
  "guests",
  "messages",
  "reviews",
  "cleaning",
  "maintenance",
  "properties",
  "listings",
  "experiences",
  "analytics",
  "team",
  "audit",
  "settings",
  "integrations",
];

const NO_MESSAGES_ROLES: readonly StaffRole[] = ["cleaner", "maintenance"];
const MESSAGES_ROLES: readonly StaffRole[] = ["owner", "admin", "manager", "support"];

test("the sidebar keeps the §8.8 order and has no Chat entry", () => {
  const keys: string[] = NAV.map((entry) => entry.key);
  assert.deepEqual(keys, SECTION_8_8_ORDER);
  assert.equal(keys.includes("chat"), false);
  assert.equal(
    NAV.some((entry) => entry.href === "/chat" || entry.href.startsWith("/chat/")),
    false,
  );
});

test("Messages is the one entry for the inbox and points at /messages", () => {
  const messages = NAV.filter((entry) => entry.key === "messages");
  assert.equal(messages.length, 1);
  assert.equal(messages[0]?.label, "Messages");
  assert.equal(messages[0]?.href, "/messages");
});

test("cleaners and maintenance get no Messages entry", () => {
  for (const role of NO_MESSAGES_ROLES) {
    const keys = new Set<string>(navFor(role).map((entry) => entry.key));
    assert.equal(keys.has("messages"), false, `${role} must not see Messages`);
    assert.equal(keys.has("chat"), false, `${role} must not see Chat`);
  }
});

test("owners, admins, managers and support see Messages in its §8.8 place", () => {
  for (const role of MESSAGES_ROLES) {
    const keys: string[] = navFor(role).map((entry) => entry.key);
    assert.ok(keys.includes("messages"), `${role} must see Messages`);
    assert.deepEqual(
      keys,
      SECTION_8_8_ORDER.filter((key) => keys.includes(key)),
      `${role} sees the §8.8 order`,
    );
  }
});

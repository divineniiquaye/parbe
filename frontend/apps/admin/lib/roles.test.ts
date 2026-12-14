import assert from "node:assert/strict";
import { test } from "node:test";

import { activeHref, navFor } from "../features/shell/nav.ts";
import {
  ALL_ROLES,
  canEditTeam,
  canManage,
  canManageExperiences,
  canOperateStays,
  canSeeAnalytics,
  canSeeChat,
  canSeeCleaning,
  canSeeGuests,
  canSeeMessages,
  canSeeReviews,
  canUploadFiles,
  canWorkAssignedTickets,
  CHAT_ROLES,
  GUEST_ROLES,
  isOwner,
  MANAGER_ROLES,
  REVIEW_ROLES,
  ROLE_LABEL,
  type StaffRole,
} from "./roles.ts";

/*
 * Role helpers for the admin portal (data-model.md §7, §10.8, api.md §21.1). The API refuses the
 * same roles on every request; these tests pin what the screens offer, so support never sees a
 * control that would only come back as 403. Each helper is checked against every role.
 */

const ROLES: readonly StaffRole[] = [
  "owner",
  "admin",
  "manager",
  "support",
  "cleaner",
  "maintenance",
];

function admitted(check: (role: StaffRole) => boolean): StaffRole[] {
  return ROLES.filter(check);
}

function navKeys(role: StaffRole): string[] {
  return navFor(role).map((entry) => entry.key);
}

test("ALL_ROLES lists every role in api.md §21.1 order, support included", () => {
  assert.deepEqual(ALL_ROLES, ROLES);
});

test("ROLE_LABEL names every role, support as Support", () => {
  assert.equal(ROLE_LABEL.support, "Support");
  for (const role of ROLES) assert.equal(typeof ROLE_LABEL[role], "string");
});

test("isOwner admits the owner only", () => {
  assert.deepEqual(admitted(isOwner), ["owner"]);
});

test("canManage (full operations) admits owner, admin and manager, never support", () => {
  assert.deepEqual(admitted(canManage), ["owner", "admin", "manager"]);
  assert.deepEqual(MANAGER_ROLES, ["owner", "admin", "manager"]);
});

test("canOperateStays admits owner, admin, manager and support (confirm, decline, check in/out)", () => {
  assert.deepEqual(admitted(canOperateStays), ["owner", "admin", "manager", "support"]);
});

test("canEditTeam admits owner and admin only", () => {
  assert.deepEqual(admitted(canEditTeam), ["owner", "admin"]);
});

test("canSeeCleaning admits owner, admin, manager and cleaner; never support or maintenance", () => {
  assert.deepEqual(admitted(canSeeCleaning), ["owner", "admin", "manager", "cleaner"]);
});

test("canManageExperiences admits owner, admin and manager; never support", () => {
  assert.deepEqual(admitted(canManageExperiences), ["owner", "admin", "manager"]);
});

test("canSeeGuests admits owner, admin and manager; never support", () => {
  assert.deepEqual(admitted(canSeeGuests), ["owner", "admin", "manager"]);
  assert.deepEqual(GUEST_ROLES, ["owner", "admin", "manager"]);
});

test("only maintenance works a ticket it is assigned to; the API refuses every other role", () => {
  assert.equal(canWorkAssignedTickets("maintenance"), true);
  for (const role of ["owner", "admin", "manager", "cleaner", "support"] as const) {
    assert.equal(canWorkAssignedTickets(role), false, role);
  }
});

test("support reads files but never uploads them; every other role uploads", () => {
  assert.equal(canUploadFiles("support"), false);
  for (const role of ["owner", "admin", "manager", "cleaner", "maintenance"] as const) {
    assert.equal(canUploadFiles(role), true, role);
  }
});

test("canSeeAnalytics admits owner, admin and manager; never support", () => {
  assert.deepEqual(admitted(canSeeAnalytics), ["owner", "admin", "manager"]);
});

test("canSeeChat and canSeeReviews admit the stay runners: owner, admin, manager and support", () => {
  assert.deepEqual(admitted(canSeeChat), ["owner", "admin", "manager", "support"]);
  assert.deepEqual(admitted(canSeeReviews), ["owner", "admin", "manager", "support"]);
  assert.deepEqual(CHAT_ROLES, ["owner", "admin", "manager", "support"]);
  assert.deepEqual(REVIEW_ROLES, ["owner", "admin", "manager", "support"]);
});

test("canSeeMessages admits the stay runners: owner, admin, manager and support", () => {
  assert.deepEqual(admitted(canSeeMessages), ["owner", "admin", "manager", "support"]);
});

test("support cannot see Team, Audit, Integrations, Cleaning, Listings, Guests or Analytics", () => {
  assert.equal(
    canManage("support"),
    false,
    "Team, Audit, Integrations and Listings follow canManage",
  );
  assert.equal(canEditTeam("support"), false);
  assert.equal(canSeeCleaning("support"), false);
  assert.equal(canSeeGuests("support"), false);
  assert.equal(canSeeAnalytics("support"), false);
});

test("support cannot create, edit or cancel reservations or blocks, or edit properties", () => {
  // Writes to stays, blocks, properties, listings and the website all sit behind canManage.
  assert.equal(canManage("support"), false);
  // Confirm, decline and check in/out are the only stay writes support keeps.
  assert.equal(canOperateStays("support"), true);
});

test("support cannot quote or decline experiences", () => {
  assert.equal(canManageExperiences("support"), false);
});

test("cleaner and maintenance keep their own narrow surfaces", () => {
  for (const role of ["cleaner", "maintenance"] as const) {
    assert.equal(canManage(role), false);
    assert.equal(canOperateStays(role), false);
    assert.equal(canSeeChat(role), false);
    assert.equal(canSeeReviews(role), false);
    assert.equal(canSeeMessages(role), false);
    assert.equal(canSeeGuests(role), false);
  }
  assert.equal(canSeeCleaning("cleaner"), true);
  assert.equal(canSeeCleaning("maintenance"), false);
});

test("sidebar: each role sees exactly its entries, in design-tokens §8.8 order", () => {
  assert.deepEqual(navKeys("owner"), [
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
  ]);
  assert.deepEqual(navKeys("manager"), navKeys("owner"));
  assert.deepEqual(navKeys("support"), [
    "dashboard",
    "calendar",
    "reservations",
    "messages",
    "reviews",
    "maintenance",
    "properties",
    "settings",
  ]);
  assert.deepEqual(navKeys("cleaner"), [
    "dashboard",
    "cleaning",
    "maintenance",
    "properties",
    "settings",
  ]);
  assert.deepEqual(navKeys("maintenance"), ["dashboard", "maintenance", "properties", "settings"]);
});

test("support's sidebar hides Team, Audit, Integrations, Cleaning, Listings, Guests, Experiences and Analytics", () => {
  const visible = new Set(navKeys("support"));
  for (const hidden of [
    "team",
    "audit",
    "integrations",
    "cleaning",
    "listings",
    "guests",
    "experiences",
    "analytics",
  ]) {
    assert.equal(visible.has(hidden), false, `support sees ${hidden}`);
  }
});

test("only owners, admins and managers see Guests, right after Reservations", () => {
  for (const role of ROLES) {
    assert.equal(
      navKeys(role).includes("guests"),
      MANAGER_ROLES.includes(role),
      `${role} sees the wrong Guests entry`,
    );
  }
  const keys = navKeys("owner");
  assert.equal(keys.indexOf("guests"), keys.indexOf("reservations") + 1);
  assert.equal(navFor("owner").find((entry) => entry.key === "guests")?.href, "/guests");
  assert.equal(
    activeHref("/guests/u_6f1c7e2a-3b4d-4c5e-8f90-123456789abc", navFor("owner")),
    "/guests",
  );
});

test("Messages sits after Guests and before Reviews, and never for cleaners/maintenance", () => {
  const keys = navKeys("owner");
  assert.equal(keys.indexOf("messages"), keys.indexOf("guests") + 1);
  assert.equal(keys.indexOf("reviews"), keys.indexOf("messages") + 1);
  assert.equal(navFor("owner").find((entry) => entry.key === "messages")?.href, "/messages");
  assert.equal(
    navFor("support").some((entry) => entry.key === "messages"),
    true,
  );
  assert.equal(navKeys("owner").includes("chat"), false, "the Chat entry is gone");
  for (const role of ["cleaner", "maintenance"] as const) {
    assert.equal(
      navFor(role).some((entry) => entry.key === "messages"),
      false,
      `${role} must not see Messages`,
    );
  }
});

test("only the stay runners see Reviews, right after Messages; cleaners and maintenance do not", () => {
  for (const role of ROLES) {
    assert.equal(
      navKeys(role).includes("reviews"),
      REVIEW_ROLES.includes(role),
      `${role} sees the wrong Reviews entry`,
    );
  }
  for (const role of ["cleaner", "maintenance"] as const) {
    assert.equal(navKeys(role).includes("reviews"), false, `${role} sees Reviews`);
    assert.equal(canSeeReviews(role), false, `${role} may moderate reviews`);
  }
  const keys = navKeys("owner");
  assert.equal(keys.indexOf("reviews"), keys.indexOf("messages") + 1);
  assert.equal(navFor("owner").find((entry) => entry.key === "reviews")?.href, "/reviews");
  assert.equal(activeHref("/reviews", navFor("owner")), "/reviews");
});

test("only owners, admins and managers see Experiences in the sidebar", () => {
  for (const role of ROLES) {
    assert.equal(
      navKeys(role).includes("experiences"),
      MANAGER_ROLES.includes(role),
      `${role} sees the wrong Experiences entry`,
    );
  }
});

test("Experiences sits after Listings, and Analytics sits after Experiences and before Team", () => {
  const keys = navKeys("owner");
  const experiences = keys.indexOf("experiences");
  const analytics = keys.indexOf("analytics");
  assert.equal(experiences, keys.indexOf("listings") + 1);
  assert.equal(analytics, experiences + 1);
  assert.equal(analytics, keys.indexOf("team") - 1);
  assert.equal(navFor("owner").find((entry) => entry.key === "experiences")?.href, "/experiences");
  assert.equal(navFor("owner").find((entry) => entry.key === "analytics")?.href, "/analytics");
});

test("the Experiences path marks its own sidebar entry", () => {
  assert.equal(activeHref("/experiences", navFor("owner")), "/experiences");
});

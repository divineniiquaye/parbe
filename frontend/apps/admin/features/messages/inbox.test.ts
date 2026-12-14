import assert from "node:assert/strict";
import { test } from "node:test";

import { canSeeChat, canSeeMessages, type StaffRole } from "../../lib/roles.ts";
import {
  canOpenInbox,
  messagesHref,
  movedPermanently,
  parseMessagesTab,
  redirectTarget,
} from "./inbox.ts";

/*
 * The one inbox (design-tokens.md §8.8, MS-02): the tab state in `?tab=`, the contact filters that
 * keep `tab=contact`, and the permanent redirects from /chat that keep the query string.
 */

const SEES_INBOX: readonly StaffRole[] = ["owner", "admin", "manager", "support"];
const NO_INBOX: readonly StaffRole[] = ["cleaner", "maintenance"];

test("the inbox opens on Chats unless the contact form is asked for", () => {
  assert.equal(parseMessagesTab(undefined), "chats");
  assert.equal(parseMessagesTab("contact"), "contact");
  assert.equal(parseMessagesTab("chats"), "chats");
  assert.equal(parseMessagesTab("unknown"), "chats");
  assert.equal(parseMessagesTab(["contact", "chats"]), "contact");
});

test("tab links keep the filter for their own tab", () => {
  assert.equal(messagesHref("chats"), "/messages");
  assert.equal(messagesHref("chats", "open"), "/messages?status=open");
  assert.equal(messagesHref("contact"), "/messages?tab=contact");
  assert.equal(messagesHref("contact", "new"), "/messages?tab=contact&status=new");
});

test("the permanent redirects from /chat keep the query string exactly as sent", () => {
  assert.equal(redirectTarget("/messages", ""), "/messages");
  assert.equal(redirectTarget("/messages", "?"), "/messages");
  assert.equal(redirectTarget("/messages", "?status=closed"), "/messages?status=closed");
  assert.equal(
    redirectTarget("/messages", "?status=open&cursor=abc"),
    "/messages?status=open&cursor=abc",
  );
  assert.equal(
    redirectTarget("/messages/chat/7c9e6679-7425-40de-944b-e07fc1f90ae7", "?status=open"),
    "/messages/chat/7c9e6679-7425-40de-944b-e07fc1f90ae7?status=open",
  );
  assert.equal(
    redirectTarget("/messages", "?status=open&status=closed"),
    "/messages?status=open&status=closed",
  );
});

test("the old /chat URLs answer 308 with the Messages location", async () => {
  const response = movedPermanently("/messages/chat/abc?status=open");
  assert.equal(response.status, 308);
  assert.equal(response.headers.get("location"), "/messages/chat/abc?status=open");
});

test("the inbox needs both the chat and the contact views: cleaners and maintenance are refused", () => {
  for (const role of NO_INBOX) {
    assert.equal(canSeeChat(role), false, `${role} sees no chat`);
    assert.equal(canSeeMessages(role), false, `${role} sees no contact messages`);
    assert.equal(canOpenInbox(role), false, `${role} gets the forbidden state`);
  }
  for (const role of SEES_INBOX) {
    assert.equal(canOpenInbox(role), true, `${role} opens the inbox`);
  }
});

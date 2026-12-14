import assert from "node:assert/strict";
import { test } from "node:test";

import { cn } from "./cn.ts";

test("token text sizes and colours do not cancel each other", () => {
  assert.equal(cn("text-slate", "text-caption"), "text-slate text-caption");
  assert.equal(cn("text-caption", "text-ink"), "text-caption text-ink");
});

test("later token of the same group wins", () => {
  assert.equal(cn("rounded-card", "rounded-btn"), "rounded-btn");
  assert.equal(cn("bg-paper", "bg-ink"), "bg-ink");
  assert.equal(cn("font-sans", "font-display"), "font-display");
});

test("font weight token does not clash with families", () => {
  assert.equal(cn("font-mono", "font-book"), "font-mono font-book");
});

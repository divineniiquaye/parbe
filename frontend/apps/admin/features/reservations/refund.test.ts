import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { test } from "node:test";

/*
 * api.md §29 and design-tokens.md §8.8: the Payments card is read-only. Refunds are issued in the
 * Paystack dashboard and only recorded here, so the admin must never grow a refund button, dialog
 * or server action. This test greps every admin source file for one; it is deliberately blunt.
 */

const ADMIN = resolve(import.meta.dirname, "../..");
const SOURCE_DIRS = [join(ADMIN, "features"), join(ADMIN, "app")];
const PAYMENTS_CARD = join(ADMIN, "features/reservations/components/payments-card.tsx");

const FORBIDDEN = [
  // A refund server action: any export named like one.
  /export\s+(?:async\s+)?(?:function|const|let)\s+\w*(?:refund|Refund)\w*/,
  // The usual names a refund mutation would take.
  /\b(?:create|issue|request|record|process|start|make)Refund/i,
  /\brefund(?:Action|Dialog|Button|Form|Mutation|Sheet)\b/i,
  // A POST to a refund route.
  /\/v1\/[^"'`\n]*refunds?[^"'`\n]*["'`][\s\S]{0,240}?method\s*:\s*["']POST/i,
  /method\s*:\s*["']POST["'][\s\S]{0,240}?\/v1\/[^"'`\n]*refunds?/i,
];

function sourceFiles(dir: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) files.push(...sourceFiles(path));
    else if (/\.(?:ts|tsx)$/.test(entry) && !entry.endsWith(".test.ts")) files.push(path);
  }
  return files;
}

test("no refund action, button or dialog exists anywhere in the admin", () => {
  const files = SOURCE_DIRS.flatMap(sourceFiles);
  assert.ok(files.length > 20, "the scan found the admin sources");

  for (const file of files) {
    const source = readFileSync(file, "utf8");
    for (const pattern of FORBIDDEN) {
      assert.doesNotMatch(
        source,
        pattern,
        `${relative(ADMIN, file)} matches ${pattern}: the admin never creates refunds`,
      );
    }
    assert.doesNotMatch(relative(ADMIN, file), /refund/i, "no refund screen or action file");
  }
});

test("the payments card is read-only: no button, dialog or handler", () => {
  const source = readFileSync(PAYMENTS_CARD, "utf8");
  assert.doesNotMatch(source, /<Button/);
  assert.doesNotMatch(source, /<Dialog/);
  assert.doesNotMatch(source, /onClick|onSubmit|onCheckedChange/);
  assert.doesNotMatch(source, /\baction\s*=/);
  assert.match(source, /Refunds are made in the Paystack dashboard/);
});

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

/*
 * The auth forms call Better Auth from the browser, so their native submit has no server action to
 * run. Before hydration a browser performs that native submit; without a method it is a GET and the
 * email, phone, password or code becomes a query parameter (SEC-03). Every form must therefore post.
 * A form added later without `method="post"` fails this test instead of leaking silently.
 */

const ROOTS = [
  fileURLToPath(new URL("./components", import.meta.url)),
  fileURLToPath(new URL("../../app/(auth)", import.meta.url)),
];

const FORM_TAG = /<form\b(?:"[^"]*"|'[^']*'|[^>"'])*>/g;

function formFiles(): Array<{ file: string; tags: string[] }> {
  return ROOTS.flatMap((root) =>
    readdirSync(root, { recursive: true, encoding: "utf8" })
      .filter((entry) => entry.endsWith(".tsx"))
      .toSorted()
      .map((entry) => {
        const file = join(root, entry);
        return { file, tags: readFileSync(file, "utf8").match(FORM_TAG) ?? [] };
      })
      .filter(({ tags }) => tags.length > 0),
  );
}

test("every auth form posts so a pre-hydration submit cannot put credentials in the URL", () => {
  const forms = formFiles().flatMap(({ file, tags }) => tags.map((tag) => ({ file, tag })));

  assert.ok(forms.length >= 9, `expected the auth forms, scanned ${forms.length}`);
  for (const { file, tag } of forms) {
    assert.match(tag, /\bmethod="post"/, `${file}: credential form must post: ${tag}`);
    assert.doesNotMatch(tag, /\bmethod="get"/i, `${file}: credential form must not get: ${tag}`);
  }
});

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

/*
 * The staff auth forms must answer a native submit without putting a credential in the URL. The
 * password sign-in and sign-up forms post natively. The verify forms pass a React action: a server
 * action renders `method="post"` itself, and the client resend action is rendered as a blocked
 * `javascript:` submit, so neither can become a GET. A form added later with neither fails this test.
 */

const ROOTS = [
  fileURLToPath(new URL("./components", import.meta.url)),
  fileURLToPath(new URL("../../app/(auth)", import.meta.url)),
];

const REACT_ACTION = /\baction=\{(?:formAction|resendAction)\}/;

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

test("every staff auth form posts so a pre-hydration submit cannot put credentials in the URL", () => {
  const forms = formFiles().flatMap(({ file, tags }) => tags.map((tag) => ({ file, tag })));

  assert.ok(forms.length >= 6, `expected the staff auth forms, scanned ${forms.length}`);
  for (const { file, tag } of forms) {
    const reactAction = REACT_ACTION.test(tag);
    assert.ok(
      /\bmethod="post"/.test(tag) || reactAction,
      `${file}: credential form must post or use a React action: ${tag}`,
    );
    assert.doesNotMatch(tag, /\bmethod="get"/i, `${file}: credential form must not get: ${tag}`);
    if (reactAction) {
      assert.match(
        file,
        /verify-email-form\.tsx$/,
        `${file}: only the verify forms may rely on a React action: ${tag}`,
      );
    }
  }
});

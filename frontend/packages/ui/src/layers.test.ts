import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { POPUP_LAYER } from "./layers.ts";

const source = (file: string) => readFileSync(new URL(file, import.meta.url), "utf8");

test("popups share the dialog and sheet layer, so one opened inside them stays on top", () => {
  for (const file of ["dialog.tsx", "sheet.tsx"]) {
    assert.ok(source(file).includes(` ${POPUP_LAYER} `), `${file} uses ${POPUP_LAYER}`);
  }
});

test("every popup positioner sets the popup layer", () => {
  const files = readdirSync(new URL(".", import.meta.url)).filter((file) => file.endsWith(".tsx"));
  const positioners = files.flatMap((file) =>
    [...source(file).matchAll(/<Base\w+\.Positioner\b[^>]*>/g)].map((match) => ({
      file,
      tag: match[0],
    })),
  );
  assert.ok(positioners.length >= 4, "select, combobox, popover and menu are covered");
  for (const { file, tag } of positioners) {
    assert.ok(tag.includes("className={POPUP_LAYER}"), `${file}: ${tag}`);
  }
});

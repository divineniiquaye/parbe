import assert from "node:assert/strict";
import { test } from "node:test";

import { applyViewportBox, subscribeVisualViewport } from "./visual-viewport.ts";

/*
 * On a phone the soft keyboard shrinks the visual viewport only (Chrome `resizes-visual`, iOS
 * Safari). The chat popup follows `visualViewport` so the header, the connection line and the
 * composer stay on screen. A fake viewport stands in for the browser object.
 */

class FakeVisualViewport extends EventTarget {
  height = 360;
  offsetTop = 0;
}

function fakeTarget() {
  return { style: {} as { top?: string; height?: string } };
}

test("with no visual viewport the popup keeps its own layout, and nothing is subscribed", () => {
  const target = fakeTarget();
  const dispose = subscribeVisualViewport(null, target);
  assert.deepEqual(target.style, {});
  dispose();
});

test("the popup takes the visual viewport's offset and height on start, resize and scroll", () => {
  const viewport = new FakeVisualViewport();
  const target = fakeTarget();
  const dispose = subscribeVisualViewport(viewport, target);

  assert.deepEqual(target.style, { top: "0px", height: "360px" });

  // The keyboard opens: the visual viewport shrinks and is panned to keep the caret in view.
  viewport.height = 300;
  viewport.offsetTop = 240;
  viewport.dispatchEvent(new Event("resize"));
  assert.deepEqual(target.style, { top: "240px", height: "300px" });

  viewport.height = 296;
  viewport.offsetTop = 244;
  viewport.dispatchEvent(new Event("scroll"));
  assert.deepEqual(target.style, { top: "244px", height: "296px" });

  dispose();
});

test("after dispose the popup no longer follows the viewport", () => {
  const viewport = new FakeVisualViewport();
  const target = fakeTarget();
  const dispose = subscribeVisualViewport(viewport, target);
  dispose();

  viewport.height = 200;
  viewport.offsetTop = 160;
  viewport.dispatchEvent(new Event("resize"));
  assert.deepEqual(target.style, { top: "0px", height: "360px" });
});

test("applyViewportBox writes whole pixels and ignores a missing viewport", () => {
  const target = fakeTarget();
  applyViewportBox(target, { offsetTop: 12.4, height: 301.6 });
  assert.deepEqual(target.style, { top: "12px", height: "302px" });

  const untouched = fakeTarget();
  applyViewportBox(untouched, null);
  assert.deepEqual(untouched.style, {});
});

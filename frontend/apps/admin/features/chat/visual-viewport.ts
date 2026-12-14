/*
 * On a phone the soft keyboard shrinks only the visual viewport (Chrome `resizes-visual`, iOS
 * Safari), so a full-height popup would be panned off screen. The mobile Sheet follows
 * `window.visualViewport` instead: its top and height are the visible box, so the header, the
 * connection line and the composer stay on screen and the message log is the only scroller.
 */

export interface ViewportBox {
  offsetTop: number;
  height: number;
}

export interface VisualViewportLike extends EventTarget {
  readonly height: number;
  readonly offsetTop: number;
}

export interface ViewportTarget {
  style: { top?: string; height?: string };
}

export function applyViewportBox(target: ViewportTarget, box: ViewportBox | null): void {
  if (!box) return;
  target.style.top = `${Math.round(box.offsetTop)}px`;
  target.style.height = `${Math.round(box.height)}px`;
}

export function subscribeVisualViewport(
  viewport: VisualViewportLike | null,
  target: ViewportTarget,
): () => void {
  if (!viewport) return () => {};
  const sync = () => {
    applyViewportBox(target, { offsetTop: viewport.offsetTop, height: viewport.height });
  };
  sync();
  viewport.addEventListener("resize", sync);
  viewport.addEventListener("scroll", sync);
  return () => {
    viewport.removeEventListener("resize", sync);
    viewport.removeEventListener("scroll", sync);
  };
}

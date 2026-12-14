import { ImageResponse } from "next/og";
import type { CSSProperties } from "react";

import { MARK_BODY_PATH, MARK_DOOR_PATH, palette } from "@superhost/brand";

export const alt = "Ebaar Homes — Luxury serviced apartments in Accra";
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

async function loadAnton(): Promise<ArrayBuffer | null> {
  try {
    const css = await (
      await fetch("https://fonts.googleapis.com/css2?family=Anton:wght@400&display=swap")
    ).text();
    const url = css.match(/url\((https:\/\/[^)]+)\) format\('(?:opentype|truetype)'\)/)?.[1];
    if (!url) return null;
    const response = await fetch(url);
    return response.ok ? await response.arrayBuffer() : null;
  } catch {
    return null;
  }
}

// Constant styles: react-perf (jsx-no-new-object-as-prop) flags literals built in the render scope.
const CARD: CSSProperties = {
  width: "100%",
  height: "100%",
  display: "flex",
  justifyContent: "space-between",
  alignItems: "stretch",
  background: palette.canvas,
  color: palette.ink,
  padding: 72,
};
const COLUMN: CSSProperties = {
  display: "flex",
  flexDirection: "column",
  justifyContent: "space-between",
  width: 720,
};
const BRAND_ROW: CSSProperties = { display: "flex", alignItems: "center", gap: 18 };
const WORDMARK_TEXT: CSSProperties = { display: "flex", fontSize: 40, letterSpacing: -0.4 };
const DESCRIPTOR: CSSProperties = {
  display: "flex",
  paddingLeft: 16,
  borderLeft: `1px solid ${palette.mortar}`,
  fontSize: 18,
  letterSpacing: 1,
  color: palette.slate,
};
const HEADLINE_TEXT: CSSProperties = {
  display: "flex",
  fontSize: 116,
  lineHeight: 0.9,
  letterSpacing: -3,
};
const BLOCK: CSSProperties = {
  display: "flex",
  alignItems: "flex-end",
  justifyContent: "center",
  width: 300,
  height: 420,
  paddingBottom: 36,
  background: palette.terracotta,
  borderRadius: "150px 150px 0 0",
};

function withFamily(fontFamily: string, base: CSSProperties): CSSProperties {
  return { fontFamily, ...base };
}

export default async function OpengraphImage() {
  const anton = await loadAnton();
  const display = anton ? "Anton" : "sans-serif";

  return new ImageResponse(
    <div style={CARD}>
      <div style={COLUMN}>
        <div style={BRAND_ROW}>
          <svg width="56" height="56" viewBox="0 0 24 24">
            <path d={MARK_BODY_PATH} fill={palette.terracotta} />
            <path d={MARK_DOOR_PATH} fill={palette.ink} />
          </svg>
          <div style={withFamily(display, WORDMARK_TEXT)}>EBAAR</div>
          <div style={DESCRIPTOR}>HOMES</div>
        </div>
        <div style={withFamily(display, HEADLINE_TEXT)}>APARTMENTS THAT FEEL LIKE HOME.</div>
      </div>
      <div style={BLOCK}>
        <svg width="200" height="200" viewBox="0 0 24 24">
          <path d={MARK_BODY_PATH} fill={palette.ink} />
          <path d={MARK_DOOR_PATH} fill={palette.terracotta} />
        </svg>
      </div>
    </div>,
    {
      ...size,
      fonts: anton ? [{ name: "Anton", data: anton, weight: 400, style: "normal" }] : [],
    },
  );
}

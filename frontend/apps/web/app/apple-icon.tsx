import { ImageResponse } from "next/og";
import type { CSSProperties } from "react";

import { MARK_BODY_PATH, MARK_SEAM_PATH, palette } from "@parbe/brand";

export const size = { width: 180, height: 180 };
export const contentType = "image/png";

const TILE: CSSProperties = {
  width: "100%",
  height: "100%",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  background: palette.canvas,
  borderRadius: 24,
};

export default function AppleIcon() {
  return new ImageResponse(
    <div style={TILE}>
      <svg width="120" height="120" viewBox="0 0 24 24">
        <path d={MARK_BODY_PATH} fill={palette.terracotta} />
        <path d={MARK_SEAM_PATH} fill={palette.ink} />
      </svg>
    </div>,
    { ...size },
  );
}

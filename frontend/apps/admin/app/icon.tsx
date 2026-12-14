import { ImageResponse } from "next/og";
import type { CSSProperties } from "react";

import { MARK_BODY_PATH, MARK_DOOR_PATH, palette } from "@superhost/brand";

export const size = { width: 64, height: 64 };
export const contentType = "image/png";

// Constant style: react-perf (jsx-no-new-object-as-prop) flags literals built in the render scope.
const TILE: CSSProperties = {
  width: "100%",
  height: "100%",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  background: palette.canvas,
  borderRadius: 8,
};

export default function Icon() {
  return new ImageResponse(
    <div style={TILE}>
      <svg width="44" height="44" viewBox="0 0 24 24">
        <path d={MARK_BODY_PATH} fill={palette.terracotta} />
        <path d={MARK_DOOR_PATH} fill={palette.ink} />
      </svg>
    </div>,
    { ...size },
  );
}

export const palette = {
  terracotta: "#bc805a",
  sandy: "#d4a47d",
  sand: "#c5ae8d",
  canvas: "#e5d8bf",
  taupe: "#887b6c",
  mortar: "#a99c8b",
  ink: "#2a1d15",
  umber: "#3d2b20",
  slate: "#4e3f33",
  paper: "#fbf7f0",
  mist: "#f1e9db",
  clay: "#7e4a2c",
  danger: "#9b1c1c",
} as const;

export type PaletteName = keyof typeof palette;

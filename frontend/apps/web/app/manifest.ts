import type { MetadataRoute } from "next";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Parbe",
    short_name: "Parbe",
    description: "Parbe: a production-ready platform foundation.",
    start_url: "/",
    display: "standalone",
    background_color: "#F4EFE6",
    theme_color: "#2E2A24",
    icons: [{ src: "/icon", sizes: "64x64", type: "image/png" }],
  };
}

import type { MetadataRoute } from "next";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Ebaar Homes",
    short_name: "Ebaar",
    description:
      "Luxury serviced apartments and bookable spaces in Accra, hosted directly by Ebaar Homes.",
    start_url: "/",
    display: "standalone",
    background_color: "#F4EFE6",
    theme_color: "#2E2A24",
    icons: [{ src: "/icon", sizes: "64x64", type: "image/png" }],
  };
}

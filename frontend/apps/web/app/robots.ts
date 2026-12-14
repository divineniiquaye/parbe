import type { MetadataRoute } from "next";

const BASE = (process.env.NEXT_PUBLIC_WEB_URL ?? "https://ebaarhomes.com").replace(/\/+$/, "");

export default function robots(): MetadataRoute.Robots {
  return {
    rules: [
      {
        userAgent: "*",
        allow: "/",
        disallow: [
          "/bookings",
          "/account",
          "/sign-in",
          "/sign-up",
          "/verify",
          "/forgot-password",
          "/homes/*/book",
        ],
      },
    ],
    sitemap: `${BASE}/sitemap.xml`,
    host: BASE,
  };
}

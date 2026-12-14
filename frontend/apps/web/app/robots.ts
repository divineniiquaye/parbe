import type { MetadataRoute } from "next";

const BASE = (process.env.NEXT_PUBLIC_WEB_URL ?? "https://parbe.example").replace(/\/+$/, "");

export default function robots(): MetadataRoute.Robots {
  return {
    rules: [
      {
        userAgent: "*",
        allow: "/",
        disallow: ["/account", "/sign-in", "/sign-up", "/verify"],
      },
    ],
    sitemap: `${BASE}/sitemap.xml`,
    host: BASE,
  };
}

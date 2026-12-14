import type { MetadataRoute } from "next";

const BASE = (process.env.NEXT_PUBLIC_WEB_URL ?? "https://parbe.example").replace(/\/+$/, "");

// Only public pages are listed. The auth and account pages are private and excluded in robots.ts.
export default function sitemap(): MetadataRoute.Sitemap {
  return [{ url: `${BASE}/`, changeFrequency: "monthly", priority: 1 }];
}

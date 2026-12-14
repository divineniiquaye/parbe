import type { MetadataRoute } from "next";

import type { PublicPropertySummary } from "@superhost/validation";

import { publicApi } from "../lib/api";

const BASE = (process.env.NEXT_PUBLIC_WEB_URL ?? "https://ebaarhomes.com").replace(/\/+$/, "");

export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  const staticPages: MetadataRoute.Sitemap = [
    "",
    "/homes",
    "/spaces",
    "/experiences",
    "/about",
    "/contact",
    "/refund-policy",
    "/privacy",
    "/terms",
  ].map((path) => ({
    url: `${BASE}${path}`,
    changeFrequency: path === "/homes" || path === "/spaces" ? "daily" : "monthly",
    priority: path === "" ? 1 : 0.6,
  }));
  try {
    const page = await publicApi<{ data: PublicPropertySummary[] }>("/v1/public/properties", {
      revalidate: 3600,
    });
    return [
      ...staticPages,
      ...page.data.map((home) => ({
        url: `${BASE}/homes/${home.slug}`,
        changeFrequency: "weekly" as const,
        priority: 0.8,
      })),
    ];
  } catch {
    return staticPages;
  }
}

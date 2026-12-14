import type { NextConfig } from "next";

import { blobStoreHost } from "./lib/blob-host";

/*
 * Only this store's images are optimized. The host comes from BLOB_READ_WRITE_TOKEN (its store id), so
 * next/image cannot be used as an open proxy for other Blob stores (review RV-04 S1). Without a token at
 * build time the list is empty, and the app cannot upload anyway.
 */
const blobHost = blobStoreHost(process.env.BLOB_READ_WRITE_TOKEN);

const nextConfig: NextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  // The repo's AGENTS.md is the agent guide; do not write a second one into this app.
  agentRules: false,
  // Workspace packages are consumed as TypeScript source.
  transpilePackages: ["@superhost/brand", "@superhost/ui", "@superhost/validation"],
  // Uploaded photos and documents are served from the public Vercel Blob store (development-plan §6).
  images: {
    remotePatterns: blobHost ? [{ protocol: "https", hostname: blobHost }] : [],
  },
  // Security headers on every response (QA PROD-017): no framing, no MIME sniffing, a strict
  // referrer and HSTS with subdomains. Inline scripts are untouched, so no CSP beyond framing.
  async headers() {
    return [
      {
        source: "/(.*)",
        headers: [
          { key: "X-Frame-Options", value: "DENY" },
          { key: "Content-Security-Policy", value: "frame-ancestors 'none'" },
          { key: "X-Content-Type-Options", value: "nosniff" },
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
          {
            key: "Strict-Transport-Security",
            value: "max-age=63072000; includeSubDomains",
          },
        ],
      },
    ];
  },
};

export default nextConfig;

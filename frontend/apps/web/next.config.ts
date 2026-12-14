import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  // Property photos are public Vercel Blob objects (design-tokens.md §6).
  images: {
    remotePatterns: [
      {
        protocol: "https",
        hostname: "*.public.blob.vercel-storage.com",
        pathname: "/**",
      },
    ],
  },
  // Workspace packages are consumed as TypeScript source.
  transpilePackages: [
    "@superhost/auth",
    "@superhost/brand",
    "@superhost/ui",
    "@superhost/validation",
  ],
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

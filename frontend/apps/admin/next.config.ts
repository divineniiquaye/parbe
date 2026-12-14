import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  // Repository-wide rules live in the root docs (CONTRIBUTING.md), not in this app.
  agentRules: false,
  // Workspace packages are consumed as TypeScript source.
  transpilePackages: ["@parbe/brand", "@parbe/ui", "@parbe/validation"],
  // Security headers on every response: no framing, no MIME sniffing, a strict referrer and HSTS
  // with subdomains. Inline scripts are untouched, so no CSP beyond framing.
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

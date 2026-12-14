import type { Metadata, Viewport } from "next";

import { palette } from "@superhost/brand";
import { display, mono, sans } from "@superhost/brand/fonts";

import { JsonLd, organizationJsonLd, siteDescription } from "../features/marketing";

import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://ebaarhomes.com"),
  title: "Ebaar Homes — Luxury Serviced Apartments & Spaces in Accra",
  description: siteDescription,
  applicationName: "Ebaar Homes",
  authors: [{ name: "Ebaar Homes Limited" }],
  creator: "Ebaar Homes Limited",
  publisher: "Ebaar Homes Limited",
  keywords: [
    "serviced apartments Accra",
    "luxury apartments Accra",
    "short stay Accra",
    "apartment rental Accra",
    "Osu apartments",
    "Labone apartments",
    "Cantonments apartments",
    "East Legon apartments",
    "event space Accra",
    "pool booking Accra",
    "venue hire Accra",
  ],
  openGraph: {
    type: "website",
    locale: "en_GB",
    siteName: "Ebaar Homes",
    title: "Ebaar Homes — Luxury Serviced Apartments & Spaces in Accra",
    description: siteDescription,
    url: "/",
  },
  twitter: {
    card: "summary_large_image",
    title: "Ebaar Homes — Luxury Serviced Apartments & Spaces in Accra",
    description: siteDescription,
  },
};

export const viewport: Viewport = {
  themeColor: palette.canvas,
  width: "device-width",
  initialScale: 1,
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html
      lang="en"
      data-scroll-behavior="smooth"
      className={`${display.variable} ${sans.variable} ${mono.variable}`}
    >
      <body>
        <a
          href="#main"
          className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-btn-sm focus:bg-ink focus:px-4 focus:py-3 focus:text-paper"
        >
          Skip to content
        </a>
        <JsonLd json={JSON.stringify(organizationJsonLd())} />
        <noscript>
          {/* Motion sets its start state inline; without scripts, show everything at rest. */}
          <style>
            {
              '[style*="transform"]{transform:none!important}[style*="opacity: 0"]{opacity:1!important}'
            }
          </style>
        </noscript>
        {children}
      </body>
    </html>
  );
}

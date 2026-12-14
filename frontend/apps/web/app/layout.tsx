import type { Metadata, Viewport } from "next";

import { palette } from "@parbe/brand";
import { display, mono, sans } from "@parbe/brand/fonts";

import "./globals.css";

const TITLE = "Parbe — Production-ready platform foundation";
const DESCRIPTION =
  "Production-ready platform foundation: identity, organizations, roles, invitations and an audit trail.";

export const metadata: Metadata = {
  metadataBase: new URL("https://parbe.example"),
  title: TITLE,
  description: DESCRIPTION,
  applicationName: "Parbe",
  authors: [{ name: "Parbe" }],
  creator: "Parbe",
  publisher: "Parbe",
  openGraph: {
    type: "website",
    locale: "en_US",
    siteName: "Parbe",
    title: TITLE,
    description: DESCRIPTION,
    url: "/",
  },
  twitter: {
    card: "summary_large_image",
    title: TITLE,
    description: DESCRIPTION,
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
        {children}
      </body>
    </html>
  );
}

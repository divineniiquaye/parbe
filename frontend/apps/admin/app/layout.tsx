import type { Metadata, Viewport } from "next";

import { palette } from "@parbe/brand";
import { display, mono, sans } from "@parbe/brand/fonts";
import { ToastProvider } from "@parbe/ui";

import "./globals.css";

export const metadata: Metadata = {
  title: {
    default: "Parbe",
    template: "%s · Parbe",
  },
  description: "Production-ready platform workspace.",
  applicationName: "Parbe",
  // The admin app is for signed-in members only; keep it out of search indexes.
  robots: { index: false, follow: false },
};

export const viewport: Viewport = {
  themeColor: palette.canvas,
  width: "device-width",
  initialScale: 1,
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en" className={`${display.variable} ${sans.variable} ${mono.variable}`}>
      <body>
        <a
          href="#main"
          className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-btn-sm focus:bg-ink focus:px-4 focus:py-3 focus:text-paper"
        >
          Skip to content
        </a>
        <ToastProvider>{children}</ToastProvider>
      </body>
    </html>
  );
}

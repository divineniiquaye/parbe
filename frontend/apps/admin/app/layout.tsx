import type { Metadata, Viewport } from "next";

import { palette } from "@superhost/brand";
import { display, mono, sans } from "@superhost/brand/fonts";
import { ToastProvider } from "@superhost/ui";

import "./globals.css";

export const metadata: Metadata = {
  title: {
    default: "Ebaar Homes",
    template: "%s · Ebaar Homes",
  },
  description: "Staff operations for Ebaar Homes.",
  applicationName: "Ebaar Homes",
  // The portal is for signed-in operators only; keep it out of search indexes.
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

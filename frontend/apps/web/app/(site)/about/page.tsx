import type { Metadata } from "next";

import { AboutPage, aboutPage, pageMetadata } from "../../../features/marketing";

export const metadata: Metadata = pageMetadata({
  path: "/about",
  title: aboutPage.meta.title,
  description: aboutPage.meta.description,
});

export default function AboutRoute() {
  return <AboutPage />;
}

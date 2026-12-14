import type { Metadata } from "next";

import { todayIso } from "@superhost/ui";
import type { PublicPropertySummary } from "@superhost/validation";

import {
  Contact,
  Faq,
  FinalCta,
  Hero,
  HomesSection,
  HowItWorks,
  SpacesSection,
  WhyDirect,
} from "../../features/marketing";
import { publicApi } from "../../lib/api";

export const metadata: Metadata = {
  alternates: { canonical: "/" },
};

export default async function HomePage() {
  // The marketing page stays up while the API is unavailable: the sections below then show the
  // empty state, and the next revalidation picks the homes up again.
  const [homes, spaces] = await Promise.all([
    publicApi<{ data: PublicPropertySummary[] }>("/v1/public/properties", {
      query: { kind: "apartment" },
      revalidate: 60,
    }).catch(() => ({ data: [] as PublicPropertySummary[] })),
    publicApi<{ data: PublicPropertySummary[] }>("/v1/public/properties", {
      query: { kind: "space" },
      revalidate: 60,
    }).catch(() => ({ data: [] as PublicPropertySummary[] })),
  ]);

  return (
    <>
      <Hero homes={homes.data} today={todayIso()} />
      <HomesSection homes={homes.data} />
      <SpacesSection spaces={spaces.data} />
      <WhyDirect />
      <HowItWorks />
      <Faq />
      <Contact />
      <FinalCta />
    </>
  );
}

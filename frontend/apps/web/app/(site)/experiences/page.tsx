import type { Metadata } from "next";

import type { PublicExperience } from "@superhost/validation";

import { ExperiencesPage, experiencesPage, pageMetadata } from "../../../features/marketing";
import { publicExperiences } from "../../../lib/api";

export const metadata: Metadata = pageMetadata({
  path: "/experiences",
  title: experiencesPage.meta.title,
  description: experiencesPage.meta.description,
});

export default async function ExperiencesRoute() {
  const experiences = await publicExperiences().catch(() => [] as PublicExperience[]);
  return <ExperiencesPage experiences={experiences} />;
}

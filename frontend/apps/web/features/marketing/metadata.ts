import type { Metadata } from "next";

/*
 * Next.js merges metadata shallowly: a page that sets `openGraph` or `twitter` replaces the root
 * layout's whole object, so it loses the root's file-based image and the root's card copy
 * (node_modules/next/dist/docs …/generate-metadata.md, "Merging"). Every page that overrides either
 * block repeats the shared card through this helper (design-tokens.md §8.1).
 */

const OG_IMAGE = "/opengraph-image";
const OG_IMAGE_ALT = "Ebaar Homes — Luxury serviced apartments in Accra";

export interface PageMetadataInput {
  path: `/${string}`;
  title: string;
  description: string;
}

export function pageMetadata({ path, title, description }: PageMetadataInput): Metadata {
  return {
    title,
    description,
    alternates: { canonical: path },
    openGraph: {
      type: "website",
      siteName: "Ebaar Homes",
      title,
      description,
      url: path,
      images: [{ url: OG_IMAGE, alt: OG_IMAGE_ALT }],
    },
    twitter: {
      card: "summary_large_image",
      title,
      description,
      images: [{ url: OG_IMAGE, alt: OG_IMAGE_ALT }],
    },
  };
}

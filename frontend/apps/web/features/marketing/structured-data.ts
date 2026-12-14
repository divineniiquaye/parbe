import { contactEmail, contactPhone } from "../../lib/env";
import { siteDescription } from "./content";

const BASE = "https://ebaarhomes.com";
const ID = `${BASE}/#lodging`;

export function organizationJsonLd(): Record<string, unknown> {
  return {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "LodgingBusiness",
        "@id": ID,
        name: "Ebaar Homes",
        description: siteDescription,
        url: BASE,
        logo: `${BASE}/icon`,
        image: `${BASE}/opengraph-image`,
        priceRange: "GHS",
        ...(contactEmail ? { email: contactEmail } : {}),
        ...(contactPhone ? { telephone: contactPhone } : {}),
        address: {
          "@type": "PostalAddress",
          addressLocality: "Accra",
          addressRegion: "Greater Accra",
          addressCountry: "GH",
        },
        areaServed: { "@type": "City", name: "Accra" },
      },
      {
        "@type": "WebSite",
        "@id": `${BASE}/#website`,
        url: BASE,
        name: "Ebaar Homes",
        description: siteDescription,
        inLanguage: "en-GH",
        publisher: { "@id": ID },
      },
    ],
  };
}

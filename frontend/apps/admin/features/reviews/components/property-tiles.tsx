import { Card, EmptyState } from "@superhost/ui";
import type { ReviewSummary } from "@superhost/validation";

import { PropertyBadgePill, PropertyRating } from "./review-rating";

/*
 * The row of property tiles above the review table (design-tokens.md §8.8): every non-archived
 * property from GET /v1/reviews/summary, with its published average, count and badge. Tiles are a
 * summary, not a filter; the property Select below narrows the table.
 */
export function PropertyTiles({ summary }: { summary: ReviewSummary[] }) {
  if (summary.length === 0) {
    return (
      <EmptyState label="No properties yet" action={null}>
        Ratings appear here once the org has a property and a guest reviews a stay.
      </EmptyState>
    );
  }

  return (
    <section aria-label="Property ratings" className="mb-6">
      <ul className="m-0 grid list-none grid-cols-1 gap-4 p-0 sm:grid-cols-2 xl:grid-cols-4 3xl:grid-cols-6">
        {summary.map((property) => (
          <li key={property.propertyId} className="min-w-0">
            <Card size="sm" className="flex h-full min-w-0 flex-col gap-2">
              <h2 className="m-0 break-words font-sans text-subheading font-medium text-ink">
                {property.name}
              </h2>
              <PropertyRating summary={property} />
              <div>
                <PropertyBadgePill badge={property.badge} />
              </div>
            </Card>
          </li>
        ))}
      </ul>
    </section>
  );
}

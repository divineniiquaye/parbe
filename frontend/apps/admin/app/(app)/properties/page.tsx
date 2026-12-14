import type { Metadata } from "next";
import Link from "next/link";

import { listProperties, PropertyCard } from "@/features/properties";
import { PageHeader } from "@/features/shell";
import { getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { ButtonLink, EmptyState, MonoLabel } from "@superhost/ui";

export const metadata: Metadata = { title: "Properties" };

// Constant elements: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const ADD_PROPERTY = (
  <ButtonLink as={Link} href="/properties/new" size="sm">
    Add property or space
  </ButtonLink>
);
const ADD_FIRST_PROPERTY = (
  <ButtonLink as={Link} href="/properties/new" size="sm">
    Add your first property or space
  </ButtonLink>
);

export default async function PropertiesPage({
  searchParams,
}: {
  searchParams: Promise<{ archived?: string }>;
}) {
  const { archived } = await searchParams;
  const includeArchived = archived === "1";
  const [context, page] = await Promise.all([getOrgContext(), listProperties(includeArchived)]);
  const manager = canManage(context.role);

  return (
    <>
      <PageHeader title="Properties" actions={manager ? ADD_PROPERTY : null} />

      <div className="mb-6 flex flex-wrap items-center gap-3">
        <Link
          href={includeArchived ? "/properties" : "/properties?archived=1"}
          className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4"
        >
          {includeArchived ? "Hide archived" : "Show archived"}
        </Link>
        <MonoLabel>
          {page.data.length} {page.data.length === 1 ? "property" : "properties"}
        </MonoLabel>
      </div>

      {page.data.length === 0 ? (
        <EmptyState
          label={includeArchived ? "No properties" : "Start here"}
          action={manager && !includeArchived ? ADD_FIRST_PROPERTY : null}
        >
          {includeArchived
            ? "Nothing is archived."
            : manager
              ? "Add an apartment or a bookable space with its address, capacity and access times. Listings and cleanings follow."
              : "No properties yet. Your owner, admin or manager adds them."}
        </EmptyState>
      ) : (
        <ul className="m-0 grid list-none grid-cols-1 gap-4 p-0 sm:grid-cols-2 xl:grid-cols-3 xl:gap-6 min-[120rem]:grid-cols-4">
          {page.data.map((property) => (
            <li key={property.id} className="flex">
              <PropertyCard property={property} />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

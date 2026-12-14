import type { Metadata } from "next";

import { createPropertyAction, emptyPropertyValues, PropertyForm } from "@/features/properties";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";

export const metadata: Metadata = { title: "New property or space" };

// Constant breadcrumb: react-perf (jsx-no-new-array-as-prop) flags literals made in the render.
const NEW_PROPERTY_CRUMBS: Crumb[] = [
  { label: "Properties", href: "/properties" },
  { label: "New property or space" },
];

export default async function NewPropertyPage() {
  const [context, org] = await Promise.all([getOrgContext(), getOrg()]);

  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader crumbs={NEW_PROPERTY_CRUMBS} title="New property or space" />
        <ForbiddenState what="property setup" />
      </>
    );
  }

  return (
    <>
      <PageHeader crumbs={NEW_PROPERTY_CRUMBS} title="New property or space" />
      <div className="min-w-0">
        <PropertyForm
          defaultValues={emptyPropertyValues(org.timezone)}
          action={createPropertyAction}
          cancelHref="/properties"
          submitLabel="Create property"
          orgId={context.orgId}
          enablePhotos
        />
      </div>
    </>
  );
}

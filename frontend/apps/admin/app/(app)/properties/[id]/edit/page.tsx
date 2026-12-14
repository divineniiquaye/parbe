import type { Metadata } from "next";
import { notFound } from "next/navigation";

import {
  getProperty,
  PropertyForm,
  propertyToValues,
  updatePropertyAction,
} from "@/features/properties";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { bindFirst } from "@/lib/bind";
import { getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { uuid } from "@superhost/validation";

export const metadata: Metadata = { title: "Edit property" };

function editCrumbs(id: string, name: string): Crumb[] {
  return [
    { label: "Properties", href: "/properties" },
    { label: name, href: `/properties/${id}` },
    { label: "Edit" },
  ];
}

export default async function EditPropertyPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (!uuid.safeParse(id).success) notFound();

  const [context, property] = await Promise.all([getOrgContext(), getProperty(id)]);
  if (!property) notFound();
  const crumbs = editCrumbs(id, property.name);

  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader crumbs={crumbs} title="Edit property" />
        <ForbiddenState what="property settings" />
      </>
    );
  }

  return (
    <>
      <PageHeader crumbs={crumbs} title={`Edit ${property.name}`} />
      <div className="min-w-0">
        <PropertyForm
          defaultValues={propertyToValues(property)}
          action={bindFirst(updatePropertyAction, id)}
          cancelHref={`/properties/${id}`}
          submitLabel="Save changes"
        />
      </div>
    </>
  );
}

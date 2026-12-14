import { StatusPill } from "@superhost/ui";
import type { PublicPropertyBadge } from "@superhost/validation";

export function PropertyBadgePill({
  badge,
  className,
}: {
  badge: PublicPropertyBadge | null;
  className?: string;
}) {
  if (!badge) return null;
  return <StatusPill domain="property.badge" status={badge} className={className} />;
}

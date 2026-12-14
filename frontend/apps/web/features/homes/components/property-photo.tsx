import Image from "next/image";

import { Mark } from "@superhost/ui";
import { cn } from "@superhost/ui";
import type { PublicPhoto } from "@superhost/validation";

/*
 * One property photo through `next/image` (design-tokens.md §6: `*.public.blob.vercel-storage.com`,
 * `sizes` set, `rounded-card` crops, no filters). A home with no public photos gets the sand panel
 * with the mark at `text-ink/20` and the mono label, never a stock image.
 */
export function PropertyPhoto({
  photo,
  title,
  sizes,
  priority = false,
  className,
}: {
  photo: PublicPhoto | null;
  title: string;
  sizes: string;
  priority?: boolean;
  className?: string;
}) {
  if (!photo) {
    return (
      <div
        className={cn(
          "flex flex-col items-center justify-center gap-2 overflow-hidden bg-sand",
          className,
        )}
      >
        <Mark variant="mono" decorative className="size-10 text-ink/20" />
        <span className="font-mono text-caption uppercase text-ink">Photos soon</span>
      </div>
    );
  }

  const alt = photo.caption.trim() || title;
  return (
    <div className={cn("relative overflow-hidden bg-sand", className)}>
      <Image
        src={photo.url}
        alt={alt}
        fill
        sizes={sizes}
        priority={priority}
        className="object-cover"
      />
    </div>
  );
}

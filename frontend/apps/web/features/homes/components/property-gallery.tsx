"use client";

import { ChevronLeft, ChevronRight } from "lucide-react";
import Image from "next/image";
import { type KeyboardEvent, type MouseEvent, useCallback, useState } from "react";

import { Button, cn, Dialog, DialogContent, DialogDescription, DialogTitle } from "@superhost/ui";
import type { PublicPhoto } from "@superhost/validation";

import { PropertyPhoto } from "./property-photo";

/*
 * The property gallery (design-tokens.md §6): the first photo large, up to four thumbnails, and
 * "All photos" opening a Dialog carousel that moves with the arrow keys (Escape closes and returns
 * focus to the trigger, Base UI's job). Photos are Ebaar's own public uploads only.
 */

const THUMBS = 4;

export function PropertyGallery({ photos, title }: { photos: PublicPhoto[]; title: string }) {
  const [open, setOpen] = useState(false);
  const [index, setIndex] = useState(0);
  const count = photos.length;

  const back = useCallback(() => setIndex((current) => Math.max(0, current - 1)), []);
  const forward = useCallback(
    () => setIndex((current) => Math.min(count - 1, current + 1)),
    [count],
  );

  const openGallery = useCallback(() => {
    setIndex(0);
    setOpen(true);
  }, []);

  const show = useCallback(
    (event: MouseEvent<HTMLButtonElement>) => {
      const position = Number(event.currentTarget.dataset.index ?? "0");
      if (Number.isInteger(position) && position >= 0 && position < count) setIndex(position);
    },
    [count],
  );

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      if (event.key === "ArrowLeft") {
        event.preventDefault();
        back();
      } else if (event.key === "ArrowRight") {
        event.preventDefault();
        forward();
      }
    },
    [back, forward],
  );

  if (count === 0) {
    return (
      <PropertyPhoto
        photo={null}
        title={title}
        sizes="100vw"
        className="aspect-[16/10] max-h-[560px] w-full rounded-card"
      />
    );
  }

  const [cover, ...rest] = photos;
  const thumbnails = rest.slice(0, THUMBS);
  const current = photos[index] ?? cover;
  if (!current) return null;

  return (
    <div className="flex flex-col gap-2">
      <div className="relative">
        <PropertyPhoto
          photo={cover ?? null}
          title={title}
          sizes="100vw"
          priority
          className="aspect-[16/10] max-h-[560px] w-full rounded-card"
        />
        <div className="absolute right-3 bottom-3">
          <Button
            variant="ghost"
            size="sm"
            className="border-paper bg-paper"
            onClick={openGallery}
            aria-haspopup="dialog"
          >
            All photos ({count})
          </Button>
        </div>
      </div>

      {thumbnails.length > 0 ? (
        <ul className="m-0 grid list-none grid-cols-4 gap-2 p-0">
          {thumbnails.map((photo, position) => (
            <li key={`${photo.url}|${photo.caption}`}>
              <div className="relative aspect-square overflow-hidden rounded-card-sm bg-sand">
                <Image
                  src={photo.url}
                  alt={photo.caption.trim() || `${title}, photo ${position + 2}`}
                  fill
                  sizes="(min-width: 1024px) 200px, 25vw"
                  className="object-cover"
                />
              </div>
            </li>
          ))}
        </ul>
      ) : null}

      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent
          className="max-w-4xl p-4 sm:p-6"
          onKeyDown={onKeyDown}
          aria-label={`Photos of ${title}`}
        >
          <DialogTitle className="pr-12 text-subheading">Photos</DialogTitle>
          <DialogDescription className="sr-only">
            {`${title}: ${count} ${count === 1 ? "photo" : "photos"}. Use the arrow keys to move between photos.`}
          </DialogDescription>

          <figure className="m-0 mt-4 flex flex-col gap-3">
            <div className="relative aspect-[4/3] w-full overflow-hidden rounded-card-sm bg-sand sm:aspect-[16/10]">
              <Image
                src={current.url}
                alt={current.caption.trim() || `${title}, photo ${index + 1}`}
                fill
                sizes="(min-width: 1024px) 60vw, 100vw"
                className="object-contain"
              />
            </div>
            <div className="flex flex-wrap items-center justify-between gap-3">
              <figcaption className="m-0 font-sans text-body-sm text-slate">
                {current.caption.trim() || title}
              </figcaption>
              <div className="flex items-center gap-2">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={back}
                  disabled={index === 0}
                  aria-label="Previous photo"
                >
                  <ChevronLeft aria-hidden="true" size={18} strokeWidth={1.5} />
                </Button>
                <p className="m-0 min-w-12 text-center font-mono text-caption uppercase text-slate">
                  {index + 1} / {count}
                </p>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={forward}
                  disabled={index === count - 1}
                  aria-label="Next photo"
                >
                  <ChevronRight aria-hidden="true" size={18} strokeWidth={1.5} />
                </Button>
              </div>
            </div>
            <ul className={cn("m-0 flex list-none flex-wrap gap-2 p-0")}>
              {photos.map((photo, position) => (
                <li key={`${photo.url}|dot|${photo.caption}`}>
                  <button
                    type="button"
                    onClick={show}
                    data-index={position}
                    aria-label={`Show photo ${position + 1}`}
                    aria-current={position === index ? "true" : undefined}
                    className={cn(
                      "size-11 rounded-btn-sm border-[1.5px]",
                      position === index ? "border-ink bg-mist" : "border-transparent bg-paper",
                    )}
                  >
                    <span
                      aria-hidden="true"
                      className={cn(
                        "mx-auto block size-3 rounded-full",
                        position === index ? "bg-ink" : "bg-taupe",
                      )}
                    />
                  </button>
                </li>
              ))}
            </ul>
          </figure>
        </DialogContent>
      </Dialog>
    </div>
  );
}

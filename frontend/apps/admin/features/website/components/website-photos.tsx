"use client";

import Image from "next/image";
import { useRouter } from "next/navigation";
import { type DragEvent, useCallback, useMemo, useState, useTransition } from "react";

import { Button, cn, MonoLabel, Switch, useToast } from "@superhost/ui";
import type { Upload } from "@superhost/validation";

import { savePhotoOrderAction, setPhotoPublicAction } from "../actions";

export function WebsitePhotos({ uploads, canManage }: { uploads: Upload[]; canManage: boolean }) {
  const router = useRouter();
  const toast = useToast();
  const [, startTransition] = useTransition();
  const images = useMemo(() => uploads.filter((upload) => upload.kind === "image"), [uploads]);
  const [items, setItems] = useState<Upload[]>(images);
  const [dragIndex, setDragIndex] = useState<number | null>(null);

  const persist = useCallback(
    (order: Upload[]) => {
      startTransition(async () => {
        const result = await savePhotoOrderAction(order.map((upload) => upload.id));
        if (result.ok) router.refresh();
        else toast.error("Order not saved", result.error);
      });
    },
    [router, toast],
  );

  const move = useCallback(
    (from: number, to: number) => {
      if (to < 0 || to >= items.length || from === to) return;
      const next = [...items];
      const [moved] = next.splice(from, 1);
      if (!moved) return;
      next.splice(to, 0, moved);
      setItems(next);
      persist(next);
    },
    [items, persist],
  );

  const setPublic = useCallback(
    (upload: Upload, next: boolean) => {
      startTransition(async () => {
        const result = await setPhotoPublicAction(upload.id, next);
        if (result.ok) {
          setItems((current) =>
            current.map((item) => (item.id === result.data.id ? result.data : item)),
          );
          router.refresh();
        } else {
          toast.error("Not saved", result.error);
        }
      });
    },
    [router, toast],
  );

  const dragStart = useCallback((index: number, event: DragEvent<HTMLLIElement>) => {
    setDragIndex(index);
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", String(index));
  }, []);

  const dragOver = useCallback((event: DragEvent<HTMLLIElement>) => {
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
  }, []);

  const drop = useCallback(
    (index: number, event: DragEvent<HTMLLIElement>) => {
      event.preventDefault();
      if (dragIndex !== null) move(dragIndex, index);
      setDragIndex(null);
    },
    [dragIndex, move],
  );

  const dragEnd = useCallback(() => setDragIndex(null), []);

  const publicCount = items.filter((upload) => upload.isPublic).length;

  if (items.length === 0) {
    return (
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        No photos yet. Add photos in the Files tab, then choose which ones appear on the website.
      </p>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      <MonoLabel>
        {publicCount} of {items.length} photos on the website
      </MonoLabel>
      <ul className="m-0 grid list-none grid-cols-1 gap-4 p-0 sm:grid-cols-2 xl:grid-cols-3">
        {items.map((upload, index) => (
          <PhotoCard
            key={upload.id}
            upload={upload}
            index={index}
            count={items.length}
            canManage={canManage}
            dragging={dragIndex === index}
            onMove={move}
            onToggle={setPublic}
            onDragStart={dragStart}
            onDragOver={dragOver}
            onDrop={drop}
            onDragEnd={dragEnd}
          />
        ))}
      </ul>
      <p className="m-0 font-sans text-body-sm text-slate">
        Drag a photo, or use Up and Down, to choose the order on the website. The first one is the
        cover.
      </p>
    </div>
  );
}

function PhotoCard({
  upload,
  index,
  count,
  canManage,
  dragging,
  onMove,
  onToggle,
  onDragStart,
  onDragOver,
  onDrop,
  onDragEnd,
}: {
  upload: Upload;
  index: number;
  count: number;
  canManage: boolean;
  dragging: boolean;
  onMove: (from: number, to: number) => void;
  onToggle: (upload: Upload, next: boolean) => void;
  onDragStart: (index: number, event: DragEvent<HTMLLIElement>) => void;
  onDragOver: (event: DragEvent<HTMLLIElement>) => void;
  onDrop: (index: number, event: DragEvent<HTMLLIElement>) => void;
  onDragEnd: () => void;
}) {
  const name = upload.caption || upload.originalName || "Photo";
  const startDrag = useCallback(
    (event: DragEvent<HTMLLIElement>) => onDragStart(index, event),
    [index, onDragStart],
  );
  const dropHere = useCallback(
    (event: DragEvent<HTMLLIElement>) => onDrop(index, event),
    [index, onDrop],
  );
  const up = useCallback(() => onMove(index, index - 1), [index, onMove]);
  const down = useCallback(() => onMove(index, index + 1), [index, onMove]);
  const toggle = useCallback((checked: boolean) => onToggle(upload, checked), [onToggle, upload]);

  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- drag is extra; Up/Down are the keyboard path.
    <li
      draggable={canManage}
      onDragStart={canManage ? startDrag : undefined}
      onDragOver={canManage ? onDragOver : undefined}
      onDrop={canManage ? dropHere : undefined}
      onDragEnd={canManage ? onDragEnd : undefined}
      className={cn(
        "flex min-w-0 flex-col gap-3 rounded-card-sm bg-mist p-3",
        dragging && "outline-2 outline-dashed outline-ink",
        canManage && "cursor-grab",
      )}
    >
      <a
        href={upload.url}
        target="_blank"
        rel="noopener noreferrer"
        className="block aspect-[4/3] overflow-hidden rounded-card-sm bg-paper"
        draggable={false}
      >
        <Image
          src={upload.url}
          alt={name}
          width={480}
          height={360}
          sizes="(min-width: 1280px) 30vw, (min-width: 640px) 45vw, 90vw"
          className="size-full object-cover"
          draggable={false}
        />
      </a>
      <div className="flex min-w-0 items-start justify-between gap-3">
        <div className="min-w-0">
          <span className="block truncate font-sans text-body font-medium text-ink">{name}</span>
          <MonoLabel>
            Photo {index + 1}
            {upload.isPublic ? " · on website" : " · hidden"}
          </MonoLabel>
        </div>
        <label
          htmlFor={`photo-public-${upload.id}`}
          className="flex min-h-11 shrink-0 cursor-pointer items-center gap-2"
        >
          <Switch
            id={`photo-public-${upload.id}`}
            checked={upload.isPublic}
            onCheckedChange={toggle}
            disabled={!canManage}
            aria-label={`Show ${name} on the website`}
          />
        </label>
      </div>
      {canManage ? (
        <div className="flex flex-wrap gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={up}
            disabled={index === 0}
            aria-label={`Move ${name} earlier`}
          >
            Up
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={down}
            disabled={index === count - 1}
            aria-label={`Move ${name} later`}
          >
            Down
          </Button>
        </div>
      ) : null}
    </li>
  );
}

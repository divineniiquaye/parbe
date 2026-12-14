"use client";

import { ImagePlus, X } from "lucide-react";
import Image from "next/image";
import {
  type ChangeEvent,
  type DragEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { cn, MonoLabel } from "@superhost/ui";

const ACCEPT = "image/jpeg,image/png,image/webp,image/heic";
const MAX_IMAGE_BYTES = 15 * 1024 * 1024;
const MAX_PHOTOS = 10;

export function PropertyPhotoPicker({
  files,
  onChange,
  disabled = false,
  max = MAX_PHOTOS,
}: {
  files: File[];
  onChange: (files: File[]) => void;
  disabled?: boolean;
  max?: number;
}) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const previews = useMemo(
    () => files.map((file) => ({ file, url: URL.createObjectURL(file) })),
    [files],
  );

  useEffect(
    () => () => {
      for (const preview of previews) URL.revokeObjectURL(preview.url);
    },
    [previews],
  );

  const add = useCallback(
    (incoming: FileList | File[]) => {
      const list = Array.from(incoming);
      if (list.length === 0) return;
      const remaining = max - files.length;
      if (remaining <= 0) {
        setNotice(`You can add up to ${max} photos.`);
        return;
      }

      const accepted: File[] = [];
      const problems: string[] = [];
      for (const file of list) {
        if (accepted.length >= remaining) {
          problems.push(`only ${max} photos per property`);
          break;
        }
        if (!file.type.startsWith("image/") || !ACCEPT.includes(file.type)) {
          problems.push(`${file.name} is not a JPEG, PNG, WebP or HEIC image`);
          continue;
        }
        if (file.size > MAX_IMAGE_BYTES) {
          problems.push(`${file.name} is larger than 15 MB`);
          continue;
        }
        accepted.push(file);
      }

      if (accepted.length > 0) onChange([...files, ...accepted]);
      setNotice(problems.length > 0 ? `Skipped: ${problems.join("; ")}.` : null);
    },
    [files, max, onChange],
  );

  const onFileChange = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => {
      add(event.target.files ?? []);
      event.target.value = "";
    },
    [add],
  );

  const onDrop = useCallback(
    (event: DragEvent<HTMLDivElement>) => {
      event.preventDefault();
      setDragging(false);
      if (!disabled) add(event.dataTransfer.files);
    },
    [add, disabled],
  );

  const onDragOver = useCallback((event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDragging(true);
  }, []);

  const onDragLeave = useCallback(() => setDragging(false), []);

  const remove = useCallback(
    (index: number) => onChange(files.filter((_, at) => at !== index)),
    [files, onChange],
  );

  const full = files.length >= max;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Photos</span>
        <MonoLabel>
          {files.length} / {max}
        </MonoLabel>
      </div>

      <div
        onDragOver={disabled ? undefined : onDragOver}
        onDragLeave={disabled ? undefined : onDragLeave}
        onDrop={disabled ? undefined : onDrop}
        className={cn(
          "rounded-card-sm border-[1.5px] border-dashed p-4 transition-colors duration-fast ease-out-quart motion-reduce:transition-none",
          dragging ? "border-ink bg-paper" : "border-taupe bg-mist",
          disabled && "opacity-60",
        )}
      >
        <div className="flex flex-col items-start gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div className="flex min-w-0 items-center gap-3">
            <ImagePlus
              aria-hidden="true"
              size={22}
              strokeWidth={1.5}
              className="shrink-0 text-taupe"
            />
            <div className="flex min-w-0 flex-col gap-1">
              <span className="font-sans text-body font-medium text-ink">
                {full ? "All photos chosen" : "Add photos of the property"}
              </span>
              <span className="font-sans text-body-sm text-slate">
                JPEG, PNG, WebP or HEIC, 15 MB each. You can add more later in Files.
              </span>
            </div>
          </div>
          <label
            className={cn(
              "inline-flex min-h-11 cursor-pointer items-center justify-center rounded-btn-sm border-[1.5px] border-ink bg-transparent px-4 py-2.5 font-sans text-body font-medium text-ink hover:bg-paper focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-clay",
              (disabled || full) && "cursor-not-allowed opacity-50",
            )}
          >
            <input
              ref={inputRef}
              type="file"
              accept={ACCEPT}
              multiple
              disabled={disabled || full}
              className="sr-only"
              onChange={onFileChange}
            />
            {full ? "10 photos" : "Choose photos"}
          </label>
        </div>
      </div>

      {notice ? (
        <p role="status" className="m-0 font-sans text-body-sm text-slate">
          {notice}
        </p>
      ) : null}

      {previews.length > 0 ? (
        <ul className="m-0 grid list-none grid-cols-2 gap-3 p-0 sm:grid-cols-3">
          {previews.map((preview, index) => (
            <PhotoPreview
              key={photoId(preview.file)}
              preview={preview}
              index={index}
              onRemove={remove}
              disabled={disabled}
            />
          ))}
        </ul>
      ) : null}

      <p className="m-0 font-sans text-body-sm text-slate">
        Photos upload after the property is created. Choose which ones appear on the website in the
        Website tab.
      </p>
    </div>
  );
}

interface Preview {
  file: File;
  url: string;
}

const PHOTO_IDS = new WeakMap<File, string>();
let nextPhotoId = 0;

function photoId(file: File): string {
  let id = PHOTO_IDS.get(file);
  if (id === undefined) {
    nextPhotoId += 1;
    id = `photo-${nextPhotoId}`;
    PHOTO_IDS.set(file, id);
  }
  return id;
}

function PhotoPreview({
  preview,
  index,
  onRemove,
  disabled,
}: {
  preview: Preview;
  index: number;
  onRemove: (index: number) => void;
  disabled: boolean;
}) {
  const remove = useCallback(() => onRemove(index), [index, onRemove]);
  return (
    <li className="group relative aspect-[4/3] overflow-hidden rounded-card-sm bg-mist">
      <Image
        src={preview.url}
        alt={preview.file.name}
        fill
        unoptimized
        sizes="(min-width: 640px) 33vw, 50vw"
        className="object-cover"
      />
      <button
        type="button"
        aria-label={`Remove ${preview.file.name}`}
        onClick={remove}
        disabled={disabled}
        className="absolute top-2 right-2 inline-flex size-9 cursor-pointer items-center justify-center rounded-full bg-ink/90 text-paper hover:bg-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay disabled:cursor-not-allowed disabled:opacity-50"
      >
        <X aria-hidden="true" size={16} strokeWidth={2} />
      </button>
      {index === 0 ? (
        <span className="absolute bottom-2 left-2 rounded-tag bg-paper/95 px-2 py-1 font-mono text-caption uppercase text-ink">
          Cover
        </span>
      ) : null}
    </li>
  );
}

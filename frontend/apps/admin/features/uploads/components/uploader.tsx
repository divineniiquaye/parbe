"use client";

import { upload } from "@vercel/blob/client";
import { useRouter } from "next/navigation";
import {
  type ChangeEvent,
  type CSSProperties,
  type DragEvent,
  useCallback,
  useRef,
  useState,
} from "react";

import { buttonClass, cn } from "@superhost/ui";
import {
  MAX_UPLOAD_BYTES,
  uploadContentType,
  type UploadEntity,
  type UploadInput,
} from "@superhost/validation";

import { recordUploadAction } from "../actions";

const ACCEPT = "image/jpeg,image/png,image/webp,image/heic,application/pdf";
const MULTIPART_ABOVE = 8 * 1024 * 1024;
const UPLOAD_TIMEOUT_MS = 60_000;

type ItemStatus = "uploading" | "saving" | "done" | "error";

interface QueueItem {
  key: string;
  name: string;
  status: ItemStatus;
  percent: number;
  message?: string;
}

function fillStyle(percent: number): CSSProperties {
  return { width: `${percent}%` };
}

export function Uploader({
  orgId,
  entityType,
  entityId,
  imageCount = 0,
  imageLimit,
}: {
  orgId: string;
  entityType: UploadEntity;
  entityId: string;
  imageCount?: number;
  imageLimit?: number;
}) {
  const router = useRouter();
  const [items, setItems] = useState<QueueItem[]>([]);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const controllers = useRef(new Map<string, AbortController>());

  const patch = useCallback((key: string, change: Partial<QueueItem>) => {
    setItems((current) =>
      current.map((item) => (item.key === key ? { ...item, ...change } : item)),
    );
  }, []);

  const uploadOne = useCallback(
    async (key: string, file: File, contentType: ContentType) => {
      const pathname = `org/${orgId}/${entityType}/${entityId}/${slugify(file.name)}`;
      const controller = new AbortController();
      controllers.current.set(key, controller);
      const timeout = setTimeout(() => controller.abort(), UPLOAD_TIMEOUT_MS);
      try {
        const blob = await upload(pathname, file, {
          access: "public",
          handleUploadUrl: "/api/uploads",
          clientPayload: JSON.stringify({ entityType, entityId }),
          multipart: file.size > MULTIPART_ABOVE,
          abortSignal: controller.signal,
          onUploadProgress: ({ percentage }) => patch(key, { percent: Math.round(percentage) }),
        });

        patch(key, { status: "saving", percent: 100 });
        const result = await recordUploadAction({
          entityType,
          entityId,
          url: blob.url,
          pathname: blob.pathname,
          contentType,
          sizeBytes: file.size,
          originalName: file.name.slice(0, 255),
        });
        if (result.ok) {
          patch(key, { status: "done" });
        } else {
          patch(key, { status: "error", message: result.error });
        }
      } catch {
        patch(key, {
          status: "error",
          message: controller.signal.aborted
            ? "Upload timed out or was cancelled. Choose the file again to retry."
            : "Upload failed. Check the connection and try again.",
        });
      } finally {
        clearTimeout(timeout);
        controllers.current.delete(key);
      }
    },
    [entityId, entityType, orgId, patch],
  );

  const cancelUpload = useCallback((key: string) => {
    controllers.current.get(key)?.abort();
  }, []);

  const addFiles = useCallback(
    async (files: FileList | File[]) => {
      const incoming = Array.from(files);
      if (incoming.length === 0) return;

      const remainingImages =
        imageLimit === undefined ? Number.POSITIVE_INFINITY : Math.max(0, imageLimit - imageCount);
      let acceptedImages = 0;
      const queued: { key: string; file: File; contentType: ContentType }[] = [];
      const initial: QueueItem[] = [];
      incoming.forEach((file, index) => {
        const key = `${Date.now()}-${index}-${file.name}`;
        const contentType = contentTypeOf(file);
        if (!contentType) {
          initial.push({
            key,
            name: file.name,
            status: "error",
            percent: 0,
            message: "Use a JPEG, PNG, WebP, HEIC or PDF file.",
          });
        } else if (file.size > MAX_UPLOAD_BYTES) {
          initial.push({
            key,
            name: file.name,
            status: "error",
            percent: 0,
            message: "Files must be 25 MB or smaller.",
          });
        } else if (contentType.startsWith("image/") && acceptedImages >= remainingImages) {
          initial.push({
            key,
            name: file.name,
            status: "error",
            percent: 0,
            message:
              imageLimit === undefined
                ? "Too many photos."
                : `This property already has ${imageCount} of ${imageLimit} photos. Remove one before adding another.`,
          });
        } else {
          if (contentType.startsWith("image/")) acceptedImages += 1;
          queued.push({ key, file, contentType });
          initial.push({ key, name: file.name, status: "uploading", percent: 0 });
        }
      });
      setItems((current) => [...initial, ...current].slice(0, 20));
      if (queued.length === 0) return;

      setBusy(true);
      for (const { key, file, contentType } of queued) {
        // Sequential on purpose: one file at a time keeps progress readable and the blob host calm.
        // oxlint-disable-next-line no-await-in-loop
        await uploadOne(key, file, contentType);
      }
      setBusy(false);
      router.refresh();
    },
    [imageCount, imageLimit, router, uploadOne],
  );

  // Handlers are stable callbacks (react-perf flags arrows written in the JSX).
  const onDragOver = useCallback((event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDragging(true);
  }, []);
  const onDragLeave = useCallback(() => setDragging(false), []);
  const onDrop = useCallback(
    (event: DragEvent<HTMLDivElement>) => {
      event.preventDefault();
      setDragging(false);
      void addFiles(event.dataTransfer.files);
    },
    [addFiles],
  );
  const onFileChange = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => {
      void addFiles(event.target.files ?? []);
      event.target.value = "";
    },
    [addFiles],
  );

  return (
    <div className="flex flex-col gap-4">
      <div
        onDragOver={onDragOver}
        onDragLeave={onDragLeave}
        onDrop={onDrop}
        className={cn(
          "rounded-card-sm border-[1.5px] border-dashed transition-colors duration-fast ease-out-quart motion-reduce:transition-none",
          dragging ? "border-ink bg-paper" : "border-taupe bg-mist",
        )}
      >
        <label className="flex min-h-36 cursor-pointer flex-col items-center justify-center gap-3 p-6 text-center focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-clay">
          <input
            type="file"
            accept={ACCEPT}
            multiple
            disabled={busy}
            aria-describedby="uploader-rules"
            className="sr-only"
            onChange={onFileChange}
          />
          <span className="font-sans text-body font-medium text-ink">
            {dragging ? "Drop to upload" : "Drop photos or PDFs here"}
          </span>
          <span
            className={buttonClass({
              variant: "ghost",
              size: "sm",
              className: "pointer-events-none",
            })}
          >
            {busy ? "Uploading…" : "Choose files"}
          </span>
          <span id="uploader-rules" className="max-w-prose font-sans text-body-sm text-slate">
            JPEG, PNG, WebP, HEIC or PDF, up to 25 MB each.
            {imageLimit === undefined
              ? " "
              : ` Up to ${imageLimit} photos; this property has ${imageCount}. `}
            Anyone with a file&apos;s link can open it. Upload photos and documents only: never IDs,
            passports or lock-code photos.
          </span>
        </label>
      </div>

      {items.length > 0 ? (
        <ul aria-live="polite" className="m-0 flex list-none flex-col gap-2 p-0">
          {items.map((item) => (
            <li key={item.key} className="flex flex-col gap-1 rounded-btn-sm bg-mist px-3 py-2">
              <div className="flex items-center justify-between gap-3">
                <span className="min-w-0 truncate font-sans text-body-sm text-ink">
                  {item.name}
                </span>
                <span className="flex shrink-0 items-center gap-2 font-mono text-caption uppercase text-slate">
                  {statusLabel(item)}
                  {item.status === "uploading" ? (
                    <CancelUpload itemKey={item.key} onCancel={cancelUpload} />
                  ) : null}
                </span>
              </div>
              {item.status === "uploading" ? (
                <div
                  role="progressbar"
                  aria-label={`Uploading ${item.name}`}
                  aria-valuenow={item.percent}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  className="h-2 w-full overflow-hidden rounded-full bg-taupe"
                >
                  <div className="h-full rounded-full bg-ink" style={fillStyle(item.percent)} />
                </div>
              ) : null}
              {item.status === "error" && item.message ? (
                <span className="font-sans text-body-sm text-danger">{item.message}</span>
              ) : null}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

type ContentType = UploadInput["contentType"];

export function contentTypeOf(file: File): ContentType | null {
  const raw = file.type || (/\.heic$/i.test(file.name) ? "image/heic" : "");
  const parsed = uploadContentType.safeParse(raw);
  return parsed.success ? parsed.data : null;
}

function statusLabel(item: QueueItem): string {
  if (item.status === "uploading") return `${item.percent}%`;
  if (item.status === "saving") return "Saving";
  if (item.status === "done") return "Added";
  return "Failed";
}

function CancelUpload({ itemKey, onCancel }: { itemKey: string; onCancel: (key: string) => void }) {
  const cancel = useCallback(() => onCancel(itemKey), [itemKey, onCancel]);
  return (
    <button
      type="button"
      onClick={cancel}
      className="inline-flex min-h-11 cursor-pointer items-center px-1 font-sans text-body-sm font-medium normal-case text-ink underline underline-offset-4"
    >
      Cancel
    </button>
  );
}

function slugify(name: string): string {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9.]+/g, "-")
    // Runs of dots collapse, because the token broker refuses ".." (features/uploads/paths.ts).
    .replace(/\.{2,}/g, ".")
    .replace(/^[-.]+|-+$/g, "")
    .slice(0, 120);
  return slug || "file";
}

"use client";

import { FileText } from "lucide-react";
import Image from "next/image";
import { useRouter } from "next/navigation";
import { type ChangeEvent, type FormEvent, useCallback, useState, useTransition } from "react";

import {
  Button,
  buttonClass,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  MonoLabel,
  useToast,
} from "@superhost/ui";
import type { Upload } from "@superhost/validation";

import { deleteUploadAction, updateCaptionAction } from "../actions";

export function UploadGallery({
  uploads,
  currentUserId,
  canManage,
}: {
  uploads: Upload[];
  currentUserId: string;
  canManage: boolean;
}) {
  if (uploads.length === 0) {
    return (
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        No files yet. Photos and PDFs you add appear here.
      </p>
    );
  }

  const photos = uploads.filter((upload) => upload.kind === "image");
  const documents = uploads.filter((upload) => upload.kind !== "image");

  return (
    <div className="flex flex-col gap-6">
      {photos.length > 0 ? (
        <ul className="m-0 grid list-none grid-cols-2 gap-3 p-0">
          {photos.map((upload) => (
            <li key={upload.id} className="flex min-w-0 flex-col gap-2">
              <a
                href={upload.url}
                target="_blank"
                rel="noopener noreferrer"
                className="group relative block aspect-[4/3] overflow-hidden rounded-card-sm bg-mist"
              >
                <Image
                  src={upload.url}
                  alt={upload.caption || upload.originalName || "Uploaded photo"}
                  fill
                  sizes="(min-width: 1280px) 25vw, (min-width: 768px) 33vw, 50vw"
                  className="object-cover transition-transform duration-base ease-out-quart group-hover:scale-[1.02] motion-reduce:transition-none motion-reduce:group-hover:scale-100"
                />
              </a>
              <FileActions upload={upload} currentUserId={currentUserId} canManage={canManage} />
            </li>
          ))}
        </ul>
      ) : null}

      {documents.length > 0 ? (
        <ul className="m-0 flex list-none flex-col p-0">
          {documents.map((upload) => (
            <li
              key={upload.id}
              className="flex flex-col gap-2 border-t border-mortar py-3 first:border-t-0 first:pt-0 md:flex-row md:items-center md:justify-between"
            >
              <div className="flex min-w-0 items-center gap-3">
                <FileText
                  aria-hidden="true"
                  size={20}
                  strokeWidth={1.5}
                  className="shrink-0 text-slate"
                />
                <div className="min-w-0">
                  <a
                    href={upload.url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="block truncate font-sans text-body font-medium text-ink underline-offset-4 hover:underline"
                  >
                    {upload.caption || upload.originalName || "Document"}
                  </a>
                  <MonoLabel>
                    PDF · {formatSize(upload.sizeBytes)} · {formatTime(upload.createdAt)}
                  </MonoLabel>
                </div>
              </div>
              <FileActions upload={upload} currentUserId={currentUserId} canManage={canManage} />
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

function FileActions({
  upload,
  currentUserId,
  canManage,
}: {
  upload: Upload;
  currentUserId: string;
  canManage: boolean;
}) {
  const canChange = canManage || upload.uploadedBy.userId === currentUserId;
  if (!canChange) {
    return <MonoLabel className="truncate">{upload.caption || upload.originalName}</MonoLabel>;
  }
  return (
    <div className="flex flex-wrap items-center gap-2">
      <CaptionEditor upload={upload} />
      <DeleteUpload upload={upload} />
    </div>
  );
}

function CaptionEditor({ upload }: { upload: Upload }) {
  const router = useRouter();
  const toast = useToast();
  const [editing, setEditing] = useState(false);
  const [value, setValue] = useState(upload.caption);
  const [pending, startTransition] = useTransition();

  const save = useCallback(() => {
    startTransition(async () => {
      const result = await updateCaptionAction(upload.id, value.trim());
      if (result.ok) {
        setEditing(false);
        router.refresh();
      } else {
        toast.error("Caption not saved", result.error);
      }
    });
  }, [router, toast, upload.id, value]);

  const startEditing = useCallback(() => setEditing(true), []);
  const stopEditing = useCallback(() => setEditing(false), []);
  const onCaptionChange = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    setValue(event.target.value);
  }, []);
  const onCaptionSubmit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      save();
    },
    [save],
  );

  if (!editing) {
    return (
      <Button
        variant="ghost"
        size="sm"
        onClick={startEditing}
        aria-label={`Edit caption for ${upload.originalName || "file"}`}
      >
        Caption
      </Button>
    );
  }

  return (
    <form className="flex w-full flex-wrap items-center gap-2" onSubmit={onCaptionSubmit}>
      <label className="sr-only" htmlFor={`caption-${upload.id}`}>
        Caption
      </label>
      <input
        id={`caption-${upload.id}`}
        value={value}
        maxLength={500}
        onChange={onCaptionChange}
        className="h-11 min-w-0 flex-1 rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 font-sans text-body text-ink"
      />
      <Button type="submit" size="sm" loading={pending}>
        Save
      </Button>
      <Button variant="ghost" size="sm" onClick={stopEditing}>
        Cancel
      </Button>
    </form>
  );
}

function DeleteUpload({ upload }: { upload: Upload }) {
  const router = useRouter();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [pending, startTransition] = useTransition();
  const name = upload.caption || upload.originalName || "this file";

  const remove = useCallback(() => {
    startTransition(async () => {
      const result = await deleteUploadAction(upload.id);
      if (result.ok) {
        setOpen(false);
        toast.success("File deleted", name);
        router.refresh();
      } else {
        toast.error("Could not delete", result.error);
      }
    });
  }, [name, router, toast, upload.id]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        className={buttonClass({ variant: "danger", size: "sm" })}
        aria-label={`Delete ${name}`}
      >
        Delete
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Delete {name}?</DialogTitle>
        <DialogDescription>
          The file is removed from this record and from storage. It cannot be recovered.
        </DialogDescription>
        <div className="mt-6 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
            Cancel
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={remove}>
            Delete file
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function formatTime(instant: string): string {
  return new Date(instant).toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
}

import { z } from "zod";

import {
  blobUrl,
  MAX_UPLOAD_BYTES,
  text,
  uploadContentType,
  uploadEntity,
  uuid,
} from "./common.ts";
import type { UploadEntity, UploadKind } from "./common.ts";

/* Upload metadata (api.md §11). Binary upload goes browser → Vercel Blob. */

export const uploadInput = z.strictObject({
  entityType: uploadEntity,
  entityId: uuid,
  url: blobUrl,
  pathname: text(1, 1024),
  contentType: uploadContentType,
  sizeBytes: z.number().int().min(1).max(MAX_UPLOAD_BYTES),
  originalName: text(0, 255).optional(),
  caption: text(0, 500).optional(),
});

export const uploadPatch = z.strictObject({
  caption: text(0, 500).optional(),
  isPublic: z.boolean().optional(),
  position: z.number().int().min(0).max(999).optional(),
});

export const uploadClientPayload = z.strictObject({
  entityType: uploadEntity,
  entityId: uuid,
});

/* ---- response types ---- */

export interface Upload {
  id: string;
  entityType: UploadEntity;
  entityId: string;
  kind: UploadKind;
  url: string;
  pathname: string;
  contentType: string;
  sizeBytes: number;
  originalName: string;
  caption: string;
  isPublic: boolean;
  position: number;
  uploadedBy: { userId: string; name: string };
  createdAt: string;
}

export type UploadInput = z.infer<typeof uploadInput>;
export type UploadPatch = z.infer<typeof uploadPatch>;
export type UploadClientPayload = z.infer<typeof uploadClientPayload>;

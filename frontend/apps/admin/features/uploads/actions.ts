"use server";

import { del } from "@vercel/blob";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { blobStoreHost } from "@/lib/blob-host";
import { serverEnv } from "@/lib/env";
import { getOrgContext, orgApi } from "@/lib/org";
import {
  type Upload,
  uploadInput,
  type UploadInput,
  uploadPatch,
  uuid,
} from "@superhost/validation";

import { canDiscardUnrecordedBlob, entityFolder, isOwnedBlob } from "./paths";
import { listUploads } from "./queries";
import { entityUploadAccess } from "./server";

/*
 * File metadata goes through the API (api.md §11); the bytes already sit in Vercel Blob. When the
 * API refuses the record, the blob this browser just wrote is deleted, but only under the rules in
 * discardUnrecordedBlob. The URL comes from the browser, so it is never trusted on its own.
 */

export async function recordUploadAction(input: UploadInput): Promise<ActionResult<Upload>> {
  const parsed = uploadInput.safeParse(input);
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const upload = await orgApi<Upload>("/v1/uploads", { method: "POST", body: parsed.data });
    return { ok: true, data: upload };
  } catch (error) {
    await discardUnrecordedBlob(parsed.data, error);
    return actionFailure(error);
  }
}

/*
 * Deletes the blob only when nothing can be lost by it (review RV-04 B2). Every condition must hold:
 *  1. The API answered 400: it refused the metadata before writing. 403 and 404 mean the caller has
 *     no say over this folder, 409 means a record exists, and a timeout or 5xx may have written one.
 *  2. The blob is ours: this store's host, the pathname the browser was granted, and the active
 *     org's folder for this entity.
 *  3. The caller may add files to this entity now (the same check as the token broker).
 *  4. No upload row already points at this URL. A 400 for one request does not mean the blob is
 *     unrecorded; another request may have recorded it.
 * Anything else, including a failed check, keeps the blob. A sweep job can remove unrecorded blobs later.
 */
async function discardUnrecordedBlob(input: UploadInput, error: unknown): Promise<void> {
  if (!(error instanceof ApiError)) return;

  try {
    const host = blobStoreHost(serverEnv().BLOB_READ_WRITE_TOKEN);
    if (!host) return;

    const context = await getOrgContext();
    const folder = entityFolder(context.orgId, input.entityType, input.entityId);
    const owned = isOwnedBlob({ url: input.url, pathname: input.pathname, folder, host });
    // Only an owned blob is worth checking further; the other facts short-circuit to "keep".
    const access = owned
      ? await entityUploadAccess(context.orgId, context.role, input.entityType, input.entityId)
      : "forbidden";
    const recorded =
      access === "allowed"
        ? (await listUploads(input.entityType, input.entityId)).some(
            (upload) => upload.url === input.url,
          )
        : true;

    if (!canDiscardUnrecordedBlob({ failureStatus: error.status, owned, access, recorded })) {
      return;
    }
  } catch {
    return;
  }
  await removeBlob(input.url);
}

export async function updateCaptionAction(
  id: string,
  caption: string,
): Promise<ActionResult<Upload>> {
  if (!uuid.safeParse(id).success) return failure("That file does not exist.");
  const parsed = uploadPatch.safeParse({ caption });
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const upload = await orgApi<Upload>(`/v1/uploads/${id}`, {
      method: "PATCH",
      body: parsed.data,
    });
    return { ok: true, data: upload };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function deleteUploadAction(id: string): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That file does not exist.");

  try {
    const removed = await orgApi<{ id: string; url: string }>(`/v1/uploads/${id}`, {
      method: "DELETE",
    });
    await removeBlob(removed.url);
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

async function removeBlob(url: string): Promise<void> {
  try {
    await del(url);
  } catch {
    // oxlint-disable-next-line no-console -- operator log: the URL is public already, no secrets
    console.error("blob delete failed", url);
  }
}

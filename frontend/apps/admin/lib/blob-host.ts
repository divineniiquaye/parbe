/*
 * The public host of the Vercel Blob store that a read/write token belongs to. A token is
 * `vercel_blob_rw_<storeId>_<secret>` and the store serves its files from
 * `<storeId>.public.blob.vercel-storage.com` (api.md §11 validates the same shape).
 *
 * Pure on purpose: next.config.ts calls it at build time with the token value, the server code
 * calls it at request time, and the tests call it with no environment at all.
 */

const PUBLIC_BLOB_SUFFIX = ".public.blob.vercel-storage.com";

export function blobStoreHost(token: string | undefined): string | null {
  const [prefix, kind, mode, storeId] = (token ?? "").split("_");
  if (prefix !== "vercel" || kind !== "blob" || mode !== "rw") return null;
  if (!storeId || !/^[a-z0-9]+$/i.test(storeId)) return null;
  return `${storeId.toLowerCase()}${PUBLIC_BLOB_SUFFIX}`;
}

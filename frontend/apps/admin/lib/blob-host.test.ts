import assert from "node:assert/strict";
import { test } from "node:test";

import { blobStoreHost } from "./blob-host.ts";

test("the store host comes from the token's store id", () => {
  assert.equal(
    blobStoreHost("vercel_blob_rw_AbC123xyz_s3cr3tpart"),
    "abc123xyz.public.blob.vercel-storage.com",
  );
});

test("a token that is not a read/write Blob token has no host", () => {
  assert.equal(blobStoreHost(undefined), null);
  assert.equal(blobStoreHost(""), null);
  assert.equal(blobStoreHost("sk_live_something"), null);
  assert.equal(blobStoreHost("vercel_blob_ro_abc_def"), null);
  assert.equal(blobStoreHost("vercel_blob_rw__secret"), null);
  assert.equal(blobStoreHost("vercel_blob_rw_ab-c_secret"), null);
});

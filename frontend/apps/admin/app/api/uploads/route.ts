import { handleUpload, type HandleUploadBody } from "@vercel/blob/client";
import { NextResponse } from "next/server";

import { grantUpload, type UploadRefusalStatus, UploadRefused } from "@/features/uploads/server";
import { MAX_UPLOAD_BYTES, uploadContentTypeValues } from "@superhost/validation";

/*
 * Browser → Vercel Blob token broker (development-plan §6). The file bytes never pass through
 * this route. It only decides whether the browser may upload one file to one pathname. The
 * decision lives in features/uploads/server.ts: the caller must belong to the org, the entity must
 * be visible to them and their role must allow files there. Refusals send no token.
 */

export async function POST(request: Request): Promise<Response> {
  const body = (await request.json().catch(() => null)) as HandleUploadBody | null;
  if (!body) return refuse(400, "Upload not allowed.");

  try {
    const result = await handleUpload({
      body,
      request,
      onBeforeGenerateToken: async (pathname, clientPayload) => {
        const grant = await grantUpload(request.headers, pathname, clientPayload);
        return {
          allowedContentTypes: [...uploadContentTypeValues],
          maximumSizeInBytes: MAX_UPLOAD_BYTES,
          addRandomSuffix: true,
          tokenPayload: JSON.stringify({
            orgId: grant.orgId,
            entityType: grant.entityType,
            entityId: grant.entityId,
            userId: grant.userId,
          }),
        };
      },
      // Completion is recorded by the server action that calls POST /v1/uploads, so this
      // webhook (unreachable on localhost) does nothing that the app depends on.
      onUploadCompleted: async () => {},
    });
    return NextResponse.json(result);
  } catch (error) {
    if (error instanceof UploadRefused) return refuse(error.status, error.message);
    return refuse(400, "Upload not allowed.");
  }
}

function refuse(status: UploadRefusalStatus, message: string): Response {
  return NextResponse.json({ error: message }, { status });
}

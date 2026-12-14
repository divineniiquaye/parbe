import { orgApi } from "@/lib/org";
import type { Upload, UploadEntity } from "@superhost/validation";

export async function listUploads(entityType: UploadEntity, entityId: string): Promise<Upload[]> {
  const page = await orgApi<{ data: Upload[] }>("/v1/uploads", {
    query: { entityType, entityId },
  });
  return page.data;
}

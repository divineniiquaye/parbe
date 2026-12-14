import { ApiError } from "@/lib/api";
import { Card, MonoLabel, SectionHeading } from "@superhost/ui";
import type { Upload, UploadEntity } from "@superhost/validation";

import { listUploads } from "../queries";
import { UploadGallery } from "./upload-gallery";
import { Uploader } from "./uploader";

export async function UploadsPanel({
  orgId,
  entityType,
  entityId,
  currentUserId,
  canManage,
  canUpload,
  title = "Files",
  imageLimit,
}: {
  orgId: string;
  entityType: UploadEntity;
  entityId: string;
  currentUserId: string;
  canManage: boolean;
  canUpload: boolean;
  title?: string;
  imageLimit?: number;
}) {
  let uploads: Upload[] | null = null;
  try {
    uploads = await listUploads(entityType, entityId);
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
  }

  return (
    <Card size="sm" className="flex flex-col gap-5">
      <div className="flex items-center justify-between gap-3">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          {title}
        </SectionHeading>
        {uploads ? (
          <MonoLabel>
            {uploads.length} {uploads.length === 1 ? "file" : "files"}
          </MonoLabel>
        ) : null}
      </div>

      {canUpload ? (
        <Uploader
          orgId={orgId}
          entityType={entityType}
          entityId={entityId}
          imageCount={uploads?.filter((upload) => upload.kind === "image").length ?? 0}
          imageLimit={imageLimit}
        />
      ) : null}

      {uploads ? (
        <UploadGallery uploads={uploads} currentUserId={currentUserId} canManage={canManage} />
      ) : (
        <p
          role="alert"
          className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-danger"
        >
          Files could not load. Refresh the page to try again.
        </p>
      )}
    </Card>
  );
}

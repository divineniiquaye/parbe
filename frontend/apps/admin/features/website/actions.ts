"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { type Upload, uploadPatch, uuid, type Website, websiteInput } from "@superhost/validation";

import { PROBLEM_LABEL } from "./form";

/*
 * Website settings and photo selection (api.md §17.3, §17.4). Every action validates before it
 * reaches the API; the API enforces roles, publication rules and slug uniqueness again.
 */

export async function saveWebsiteAction(
  propertyId: string,
  _previous: ActionResult<Website> | null,
  formData: FormData,
): Promise<ActionResult<Website>> {
  if (!uuid.safeParse(propertyId).success) return failure("That property does not exist.");
  const parsed = websiteInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const website = await orgApi<Website>(`/v1/properties/${propertyId}/website`, {
      method: "PUT",
      body: parsed.data,
    });
    revalidatePath(`/properties/${propertyId}`);
    revalidatePath("/properties");
    return { ok: true, data: website };
  } catch (error) {
    return websiteFailure(error);
  }
}

export async function setPhotoPublicAction(
  uploadId: string,
  isPublic: boolean,
): Promise<ActionResult<Upload>> {
  if (!uuid.safeParse(uploadId).success) return failure("That photo does not exist.");
  const parsed = uploadPatch.safeParse({ isPublic });
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const upload = await orgApi<Upload>(`/v1/uploads/${uploadId}`, {
      method: "PATCH",
      body: parsed.data,
    });
    return { ok: true, data: upload };
  } catch (error) {
    if (error instanceof ApiError && error.status === 422) {
      return failure("Only a photo of a home can be shown on the website.");
    }
    return actionFailure(error);
  }
}

export async function savePhotoOrderAction(uploadIds: string[]): Promise<ActionResult> {
  if (uploadIds.length === 0 || uploadIds.length > 500) {
    return failure("The photo order could not be saved.");
  }
  if (!uploadIds.every((id) => uuid.safeParse(id).success)) {
    return failure("The photo order could not be saved.");
  }

  try {
    // Sequential on purpose: position 0 is written before position 1, and a failure stops the run
    // instead of leaving later photos ahead of earlier ones.
    for (const [position, id] of uploadIds.entries()) {
      const parsed = uploadPatch.safeParse({ position });
      if (!parsed.success) return invalidInput(parsed.error);
      // oxlint-disable-next-line eslint/no-await-in-loop -- order matters; see above.
      await orgApi<Upload>(`/v1/uploads/${id}`, { method: "PATCH", body: parsed.data });
    }
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

function websiteFailure(error: unknown): ActionResult<never> {
  if (error instanceof ApiError) {
    if (error.status === 409) {
      return failure("Another home already uses that web address.");
    }
    if (error.status === 422) {
      const problems = error.details?.problems;
      if (Array.isArray(problems) && problems.length > 0) {
        const labels = problems
          .filter((problem): problem is keyof typeof PROBLEM_LABEL => problem in PROBLEM_LABEL)
          .map((problem) => PROBLEM_LABEL[problem]);
        const detail = labels.length > 0 ? ` ${labels.join("; ")}.` : "";
        return failure(`This home is not ready to be published:${detail}`);
      }
    }
  }
  return actionFailure(error);
}

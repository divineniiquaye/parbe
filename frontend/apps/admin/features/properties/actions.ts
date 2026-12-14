"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import {
  checklistInput,
  type ChecklistInput,
  type Property,
  propertyInput,
  propertyPatch,
  type Upload,
  uploadInput,
  type UploadInput,
  uuid,
} from "@superhost/validation";

/*
 * Property mutations (api.md §4). The form posts one JSON payload so the same validation the API
 * uses runs here first; a bad payload never reaches the API.
 */

export async function createPropertyAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = propertyInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const created = await orgApi<Property>("/v1/properties", { method: "POST", body: parsed.data });
    revalidatePath("/properties");
    revalidatePath("/dashboard");
    return { ok: true, data: { id: created.id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function updatePropertyAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(id).success) return failure("That property does not exist.");
  // PATCH accepts `null` for the vault secrets, which clears them (api.md §0).
  const parsed = propertyPatch.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    await orgApi<Property>(`/v1/properties/${id}`, { method: "PATCH", body: parsed.data });
    revalidatePath("/properties");
    revalidatePath(`/properties/${id}`);
    return { ok: true, data: { id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function recordPropertyPhotoAction(input: UploadInput): Promise<ActionResult<Upload>> {
  const parsed = uploadInput.safeParse(input);
  if (!parsed.success) return invalidInput(parsed.error);
  if (parsed.data.entityType !== "property") {
    return failure("Only property photos can be recorded here.");
  }

  try {
    const upload = await orgApi<Upload>("/v1/uploads", { method: "POST", body: parsed.data });
    revalidatePath(`/properties/${parsed.data.entityId}`);
    return { ok: true, data: upload };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function archivePropertyAction(id: string): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That property does not exist.");

  try {
    await orgApi<void>(`/v1/properties/${id}`, { method: "DELETE" });
    revalidatePath("/properties");
    revalidatePath(`/properties/${id}`);
    revalidatePath("/dashboard");
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function saveChecklistAction(
  id: string,
  _previous: ActionResult | null,
  formData: FormData,
): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That property does not exist.");
  const parsed = checklistInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    await orgApi<{ data: unknown[] }>(`/v1/properties/${id}/checklist`, {
      method: "PUT",
      body: parsed.data satisfies ChecklistInput,
    });
    revalidatePath(`/properties/${id}`);
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

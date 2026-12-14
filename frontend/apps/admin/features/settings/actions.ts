"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, invalidInput } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { type Org, orgPatch } from "@superhost/validation";

export async function updateOrgAction(
  _previous: ActionResult<Org> | null,
  formData: FormData,
): Promise<ActionResult<Org>> {
  const parsed = orgPatch.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const org = await orgApi<Org>("/v1/org", { method: "PATCH", body: parsed.data });
    revalidatePath("/", "layout");
    return { ok: true, data: org };
  } catch (error) {
    return actionFailure(error);
  }
}

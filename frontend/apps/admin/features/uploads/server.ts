import "server-only";
import { cookies } from "next/headers";

import { activeMembership } from "@/lib/active-org";
import { api, ApiError } from "@/lib/api";
import { auth } from "@/lib/auth";
import { getMe, ORG_COOKIE } from "@/lib/org";
import { type MemberRole, uploadClientPayload, type UploadEntity } from "@superhost/validation";

import { type EntityAccess, entityFolder, isEntityPathname } from "./paths";

/*
 * Who may receive a Blob upload token, and who may add a file to an entity (review RV-04 B1).
 * The membership comes from the API's own `/v1/me` list, never from the cookie alone. The role
 * rule and the entity visibility come from api.md §11, so the admin asks the API what it would
 * allow instead of guessing. Nothing here issues a token; the route does that after this returns.
 */

export type UploadRefusalStatus = 400 | 401 | 403 | 404 | 503;

export class UploadRefused extends Error {
  readonly status: UploadRefusalStatus;

  constructor(status: UploadRefusalStatus, message: string) {
    super(message);
    this.name = "UploadRefused";
    this.status = status;
  }
}

export interface UploadGrant {
  orgId: string;
  userId: string;
  entityType: UploadEntity;
  entityId: string;
}

const ENTITY_PATH: Record<UploadEntity, string> = {
  property: "/v1/properties",
  listing: "/v1/listings",
  cleaning_task: "/v1/cleaning-tasks",
  maintenance_ticket: "/v1/maintenance-tickets",
};

// Throws on any failure other than a 403 or 404 from the API, so callers fail closed.
export async function entityUploadAccess(
  orgId: string,
  role: MemberRole,
  entityType: UploadEntity,
  entityId: string,
): Promise<EntityAccess> {
  if ((entityType === "property" || entityType === "listing") && !isWriter(role)) {
    return "forbidden";
  }
  try {
    await api<unknown>(`${ENTITY_PATH[entityType]}/${encodeURIComponent(entityId)}`, { orgId });
    return "allowed";
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return "missing";
    if (error instanceof ApiError && error.status === 403) return "forbidden";
    throw error;
  }
}

// Decides whether the signed-in caller may receive an upload token for `pathname`, the pathname the
// browser asked for.
// Throws UploadRefused on any refusal; returns the verified grant otherwise.
export async function grantUpload(
  requestHeaders: Headers,
  pathname: string,
  clientPayload: string | null,
): Promise<UploadGrant> {
  const session = await auth.api.getSession({ headers: requestHeaders });
  if (!session) throw new UploadRefused(401, "Sign in to upload.");

  const payload = uploadClientPayload.safeParse(parseJson(clientPayload));
  if (!payload.success) throw new UploadRefused(400, "Upload not allowed.");
  const { entityType, entityId } = payload.data;

  try {
    const me = await getMe();
    const cookieOrgId = (await cookies()).get(ORG_COOKIE)?.value;
    const membership = activeMembership(me.memberships, cookieOrgId);
    if (!membership) throw new UploadRefused(403, "You are not a member of an organization.");

    const folder = entityFolder(membership.orgId, entityType, entityId);
    if (!isEntityPathname(pathname, folder)) {
      throw new UploadRefused(400, "Upload not allowed.");
    }

    const access = await entityUploadAccess(
      membership.orgId,
      membership.role,
      entityType,
      entityId,
    );
    if (access === "missing") {
      throw new UploadRefused(404, "That item does not exist or is not visible to you.");
    }
    if (access === "forbidden") {
      throw new UploadRefused(403, "Your role cannot add files to this.");
    }

    return { orgId: membership.orgId, userId: me.user.id, entityType, entityId };
  } catch (error) {
    if (error instanceof UploadRefused) throw error;
    throw new UploadRefused(503, "Uploads are unavailable right now. Try again.");
  }
}

function isWriter(role: MemberRole): boolean {
  return role === "owner" || role === "admin" || role === "manager";
}

function parseJson(value: string | null): unknown {
  if (!value) return null;
  try {
    return JSON.parse(value) as unknown;
  } catch {
    return null;
  }
}

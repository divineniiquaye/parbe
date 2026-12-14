import "server-only";
import { listUploads } from "@/features/uploads";
import { ApiError } from "@/lib/api";
import { formatMoney } from "@/lib/money";
import { buttonClass, Card, MonoLabel, SectionHeading, Tag } from "@superhost/ui";
import type { PropertyKind, Upload, Website } from "@superhost/validation";

import { blockingProblems, PROBLEM_LABEL } from "../form";
import { getWebsite } from "../queries";
import { publicHomeUrl } from "../url";
import { WebsiteForm } from "./website-form";
import { WebsitePhotos } from "./website-photos";

export async function WebsitePanel({
  propertyId,
  canManage,
  webBase,
  kind,
}: {
  propertyId: string;
  canManage: boolean;
  webBase: string | null;
  kind: PropertyKind;
}) {
  let website: Website;
  try {
    website = await getWebsite(propertyId);
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    return (
      <Card tone="mist" size="sm" className="flex flex-col gap-2">
        <MonoLabel>{error.status === 403 ? "No access" : "Error"}</MonoLabel>
        <p role="alert" className="m-0 font-sans text-body text-slate">
          {error.status === 403
            ? "Your role cannot open the website settings for this home."
            : "The website settings could not load. Refresh the page to try again."}
        </p>
      </Card>
    );
  }

  let uploads: Upload[] | null = null;
  try {
    uploads = await listUploads("property", propertyId);
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
  }

  const blocking = blockingProblems(website);
  const photoWarning = website.problems.includes("no_public_photo");
  const viewUrl = publicHomeUrl(webBase, website.publicUrlPath);
  const empty =
    website.title === "" &&
    website.summary === "" &&
    website.description === "" &&
    website.slug === null;

  return (
    <div className="flex flex-col gap-6">
      <Card size="sm" className="flex flex-col gap-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex min-w-0 flex-col gap-2">
            <MonoLabel>Website</MonoLabel>
            <div className="flex flex-wrap items-center gap-3">
              <Tag className={website.published ? undefined : "bg-mist text-slate"}>
                {website.published ? "Published" : "Draft"}
              </Tag>
              <span className="font-sans text-body text-slate">
                {website.directListing
                  ? `Direct listing · ${formatMoney(
                      website.directListing.nightlyPriceMinor,
                      website.directListing.currency,
                    )} a ${kind === "space" ? "day" : "night"} · ${website.directListing.status}`
                  : "No direct listing"}
              </span>
            </div>
          </div>
          {viewUrl && website.published ? (
            <a
              href={viewUrl}
              target="_blank"
              rel="noopener noreferrer"
              className={buttonClass({ variant: "ghost", size: "sm" })}
            >
              View on website
            </a>
          ) : null}
        </div>

        {blocking.length > 0 ? (
          <div className="rounded-card-sm bg-mist p-4">
            <MonoLabel>Not publishable yet</MonoLabel>
            <ul className="m-0 mt-2 flex list-disc flex-col gap-1 pl-5 font-sans text-body-sm text-slate">
              {blocking.map((problem) => (
                <li key={problem}>{PROBLEM_LABEL[problem]}</li>
              ))}
            </ul>
          </div>
        ) : null}

        {photoWarning ? (
          <p className="m-0 font-sans text-body-sm text-slate">
            Warning: no photo is shown on the website. Guests see a placeholder until you choose
            one.
          </p>
        ) : null}

        {empty ? (
          <p className="m-0 font-sans text-body-sm text-slate">
            Nothing is on the website yet. Write the public copy, add a web address and publish when
            the property is ready.
          </p>
        ) : null}
      </Card>

      <Card size="sm" className="flex flex-col gap-5">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Website page
        </SectionHeading>
        {canManage ? (
          <WebsiteForm website={website} webBase={webBase} kind={kind} />
        ) : (
          <ReadOnlyWebsite website={website} kind={kind} />
        )}
      </Card>

      <Card size="sm" className="flex flex-col gap-5">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Website photos
        </SectionHeading>
        {uploads ? (
          <WebsitePhotos key={photoKey(uploads)} uploads={uploads} canManage={canManage} />
        ) : (
          <p
            role="alert"
            className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-danger"
          >
            Photos could not load. Refresh the page to try again.
          </p>
        )}
      </Card>
    </div>
  );
}

function photoKey(uploads: Upload[]): string {
  return uploads.map((upload) => `${upload.id}:${upload.position}:${upload.isPublic}`).join("|");
}

function ReadOnlyWebsite({ website, kind }: { website: Website; kind: PropertyKind }) {
  return (
    <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
      <Field label="Web address">{website.slug ?? "No web address"}</Field>
      <Field label="Neighbourhood">{website.neighbourhood || "Not set"}</Field>
      <Field label="Title">{website.title || "Uses the property name"}</Field>
      <Field label={kind === "space" ? "Booking length" : "Stay length"}>
        {website.minNights} to {website.maxNights} {kind === "space" ? "days" : "nights"}
      </Field>
      <Field label="Summary">{website.summary || "Not set"}</Field>
      <Field label="Description">
        <span className="whitespace-pre-line">{website.description || "Not set"}</span>
      </Field>
      <Field label="Public photos">{website.publicPhotoCount}</Field>
      <div className="sm:col-span-2">
        <p className="m-0 font-sans text-body-sm text-slate">
          Only an owner, admin or manager can change website settings.
        </p>
      </div>
    </dl>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0 font-sans text-body text-ink">{children}</dd>
    </div>
  );
}

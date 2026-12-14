import Link from "next/link";

import { Logo } from "@superhost/brand";
import { ButtonLink } from "@superhost/ui";

import { appEnv } from "../../../lib/env";
import { NotificationBell } from "../../notifications";
import { nav } from "../content";
import { navSession } from "../session";
import { AccountMenu } from "./account-menu";
import { BookNowLink } from "./book-now-link";
import { NavLinks } from "./nav-links";
import { NavMenu } from "./nav-menu";

export async function Nav() {
  const session = await navSession();

  return (
    <header className="mx-auto flex h-[72px] w-full max-w-[calc(var(--container-page)+3rem)] items-center justify-between gap-3 px-4 md:px-6 lg:grid lg:h-24 lg:grid-cols-[1fr_auto_1fr] lg:gap-4">
      <Link
        prefetch={false}
        href="/"
        className="inline-flex min-h-11 items-center justify-self-start rounded-btn-sm"
      >
        <Logo variant="lockup" className="text-subheading-lg" />
      </Link>

      <nav aria-label="Main" className="hidden xl:block">
        <NavLinks links={nav.pill} />
      </nav>

      <div className="flex items-center gap-2 lg:col-start-3 lg:justify-self-end">
        {session ? (
          <div className="hidden lg:block">
            <AccountMenu name={session.name} email={session.email} />
          </div>
        ) : (
          <ButtonLink
            as={Link}
            prefetch={false}
            href="/sign-in"
            variant="ghost"
            size="sm"
            className="hidden lg:inline-flex"
          >
            Sign in
          </ButtonLink>
        )}
        {session ? <NotificationBell localhost={appEnv === "development"} /> : null}
        <BookNowLink />
        <div className="xl:hidden">
          <NavMenu groups={nav.groups} signedIn={session !== null} />
        </div>
      </div>
    </header>
  );
}

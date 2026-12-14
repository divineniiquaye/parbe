import Link from "next/link";

import { Logo } from "@superhost/brand";
import { ButtonLink, cn } from "@superhost/ui";

import { footer } from "../content";

const LINK =
  "inline-flex min-h-11 items-center font-sans text-body-sm text-mortar underline-offset-4 transition-colors duration-fast hover:text-paper hover:underline motion-reduce:transition-none";

export function Footer() {
  return (
    <footer data-tone="ink" className="bg-ink text-paper">
      <div className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 py-14 md:px-6 md:py-20">
        <div className="grid grid-cols-2 gap-x-6 gap-y-10 sm:grid-cols-3 lg:grid-cols-[minmax(0,1.4fr)_repeat(3,minmax(0,1fr))] lg:gap-x-10">
          <div className="col-span-2 flex flex-col items-start gap-4 sm:col-span-3 lg:col-span-1">
            <Link
              prefetch={false}
              href="/"
              className="inline-flex min-h-11 items-center rounded-btn-sm"
            >
              <Logo variant="lockup" tone="light" className="text-subheading-lg" />
            </Link>
            <p className="m-0 max-w-[34ch] font-sans text-body-sm leading-[1.6] text-mortar">
              {footer.tagline}
            </p>
            <ButtonLink as={Link} href="/homes" size="sm">
              Book a stay or space
            </ButtonLink>
          </div>

          {footer.columns.map((column, index) => (
            <nav
              key={column.title}
              aria-label={column.title}
              className={cn(
                "flex flex-col gap-2",
                index === footer.columns.length - 1 && "col-span-2 sm:col-span-1",
              )}
            >
              <h2 className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-sandy">
                {column.title}
              </h2>
              <ul
                className={cn(
                  "m-0 flex list-none flex-col gap-0.5 p-0",
                  index === footer.columns.length - 1 &&
                    "flex-row flex-wrap gap-x-5 sm:flex-col sm:gap-x-0",
                )}
              >
                {column.links.map((link) => (
                  <li key={link.href}>
                    <Link prefetch={false} href={link.href} className={LINK}>
                      {link.label}
                    </Link>
                  </li>
                ))}
              </ul>
            </nav>
          ))}
        </div>

        <div className="mt-12 flex flex-col gap-3 border-t border-umber pt-6 sm:flex-row sm:items-center sm:justify-between">
          <p className="m-0 font-sans text-body-sm text-mortar">{footer.copyright}</p>
          <p className="m-0 font-mono text-caption uppercase text-mortar">
            Apartments and spaces in Accra · Ghana
          </p>
        </div>
      </div>
    </footer>
  );
}

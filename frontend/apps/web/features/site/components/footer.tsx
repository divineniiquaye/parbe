import { MonoLabel } from "@parbe/ui";

export function Footer() {
  return (
    <footer className="border-t border-mortar">
      <div className="mx-auto flex w-full max-w-[calc(var(--container-page)+3rem)] flex-col gap-3 px-4 py-8 font-sans text-body-sm text-slate md:flex-row md:items-center md:justify-between md:px-6">
        <MonoLabel>Parbe</MonoLabel>
        <p className="m-0">Production-ready platform foundation.</p>
      </div>
    </footer>
  );
}

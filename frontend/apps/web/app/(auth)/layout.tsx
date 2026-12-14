import { Card } from "@parbe/ui";

import { Footer, Nav } from "../../features/site";

export default function AuthLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <div className="flex min-h-dvh flex-col">
      <div id="top" />
      <Nav />
      <main
        id="main"
        className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] flex-1 px-4 py-10 md:px-6 md:py-16"
      >
        <Card className="mx-auto w-full max-w-[440px] p-5 sm:p-8">{children}</Card>
      </main>
      <Footer />
    </div>
  );
}

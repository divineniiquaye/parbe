import { VisitBeacon } from "../../features/analytics";
import { ChatWidget } from "../../features/chat";
import { Footer, Nav } from "../../features/marketing";

export default function SiteLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <div className="flex min-h-dvh flex-col">
      <Nav />
      <main id="main" className="flex-1">
        {children}
      </main>
      <Footer />
      <ChatWidget />
      <VisitBeacon />
    </div>
  );
}

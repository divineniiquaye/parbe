import { AuthIntro } from "@/features/auth";
import { Card } from "@superhost/ui";

export default function AuthLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <div className="flex min-h-dvh items-center justify-center p-3 md:p-6">
      <main
        id="main"
        className="grid w-full max-w-[1100px] items-stretch gap-3 lg:grid-cols-[minmax(0,1fr)_minmax(0,440px)] lg:gap-6"
      >
        <div className="hidden lg:flex">
          <AuthIntro />
        </div>
        <div className="flex w-full max-w-[440px] justify-self-center">
          <Card className="w-full md:p-8">{children}</Card>
        </div>
      </main>
    </div>
  );
}

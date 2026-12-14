import { cn } from "@superhost/ui";

export function FormMessage({
  message,
  tone = "error",
  className,
}: {
  message?: string | null;
  tone?: "error" | "notice";
  className?: string;
}) {
  return (
    <p
      aria-live="polite"
      className={cn(
        "m-0 font-sans text-body-sm",
        tone === "error" ? "text-danger" : "text-slate",
        className,
      )}
    >
      {message ?? ""}
    </p>
  );
}

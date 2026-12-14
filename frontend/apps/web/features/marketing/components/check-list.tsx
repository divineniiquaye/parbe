import { Check } from "lucide-react";

export function CheckList({ items }: { items: readonly string[] }) {
  return (
    <ul className="m-0 flex list-none flex-col gap-5 p-0">
      {items.map((item) => (
        <li key={item} className="flex items-start gap-4">
          <Check
            aria-hidden="true"
            size={20}
            strokeWidth={1.75}
            className="mt-[3px] shrink-0 text-taupe"
          />
          <span className="font-sans text-subheading text-slate">{item}</span>
        </li>
      ))}
    </ul>
  );
}

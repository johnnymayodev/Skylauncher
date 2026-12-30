import { cn } from "@/lib/utils";

/** A figure's initials. Decorative: its name is beside it. */
export function FigurePicture({
  name,
  className,
}: {
  name: string;
  className?: string;
}) {
  return (
    <span
      aria-hidden
      className={cn(
        "@container grid aspect-square place-items-center overflow-hidden rounded-full bg-muted text-muted-foreground",
        className,
      )}
    >
      <span className="text-[34cqw] leading-none font-semibold">{initials(name)}</span>
    </span>
  );
}

function initials(name: string) {
  const words = name.match(/[\p{L}\p{N}]+/gu) ?? [];
  return words
    .slice(0, 2)
    .map((word) => [...word][0])
    .join("")
    .toUpperCase();
}

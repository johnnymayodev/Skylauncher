import { cn } from "@/lib/utils";

/** A figure's portrait, or its initials if there is none. Decorative: its name is beside it. */
export function FigurePicture({
  name,
  picture,
  className,
}: {
  name: string;
  /** `null` while it's not known yet, so that the initials don't flash first. */
  picture: string | null | undefined;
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
      {picture ? (
        <img src={picture} alt="" draggable={false} className="size-full" />
      ) : (
        picture === undefined && (
          <span className="text-[34cqw] leading-none font-semibold">{initials(name)}</span>
        )
      )}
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

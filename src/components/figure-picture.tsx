import type { Picture } from "@/lib/portal";
import { cn } from "@/lib/utils";

/**
 * A picture of the whole figure, or else a round one with its portrait or initials.
 * Decorative: its name is beside it.
 */
export function FigurePicture({
  name,
  picture,
  className,
  wholeClassName,
  roundClassName,
}: {
  name: string;
  picture: Picture;
  className?: string;
  /** For the pictures of whole figures only. */
  wholeClassName?: string;
  /** For the round ones only. */
  roundClassName?: string;
}) {
  if (picture?.whole) {
    return (
      <span aria-hidden className={cn("relative block aspect-square", className)}>
        <img
          src={picture.url}
          alt=""
          loading="lazy"
          draggable={false}
          // Out of the flow, because a tall picture would stretch the square.
          className={cn("absolute inset-0 size-full object-contain", wholeClassName)}
        />
      </span>
    );
  }
  return (
    <span
      aria-hidden
      className={cn(
        "@container grid aspect-square place-items-center overflow-hidden rounded-full bg-muted text-muted-foreground",
        className,
        roundClassName,
      )}
    >
      {picture ? (
        <img src={picture.url} alt="" draggable={false} className="size-full" />
      ) : (
        picture === undefined && (
          <span className="text-[34cqw] leading-none font-semibold">{initials(name)}</span>
        )
      )}
    </span>
  );
}

export function initials(name: string) {
  const words = name.match(/[\p{L}\p{N}]+/gu) ?? [];
  return words
    .slice(0, 2)
    .map((word) => [...word][0])
    .join("")
    .toUpperCase();
}

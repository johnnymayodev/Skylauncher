import type { CSSProperties, ReactNode, Ref } from "react";
import original from "@/assets/portals/original.webp";
import originalLight from "@/assets/portals/original-light.webp";
import { cn } from "@/lib/utils";

/** The picture's width divided by its height. */
const ASPECT = 1000 / 937;

/**
 * A flat picture of the portal, for when the PC or phone can't show the 3D one. It's made
 * from the 3D model, and lit when the portal can be used. It's decorative: the text says the
 * same. `children` stand on top of it.
 */
export function Portal({
  lit,
  color,
  className,
  ref,
  children,
}: {
  lit: boolean;
  /** The light's color, if a game has set one. */
  color?: [red: number, green: number, blue: number] | null;
  /** Can use `--portal-aspect`, which is `ASPECT`. */
  className?: string;
  ref?: Ref<HTMLDivElement>;
  children?: ReactNode;
}) {
  const shape = `url("${originalLight}")`;
  return (
    <div
      ref={ref}
      className={cn("relative aspect-(--portal-aspect)", className)}
      style={
        {
          "--portal-aspect": ASPECT,
          ...(color && { "--portal-light": glow(color) }),
        } as CSSProperties
      }
    >
      <img
        src={original}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full"
      />
      {/* The gray picture multiplied by the color, which keeps the plastic's texture. */}
      <div
        className={cn(
          "absolute inset-0 bg-size-[100%_100%] [background-blend-mode:multiply,normal] mask-size-[100%_100%] transition-opacity duration-700 motion-reduce:transition-none",
          lit ? "opacity-100" : "opacity-0",
        )}
        style={{
          maskImage: shape,
          backgroundImage: `${shape}, radial-gradient(ellipse 44% 34% at 50% 36%, color-mix(in oklab, var(--portal-light), white 60%), var(--portal-light))`,
        }}
      />
      {/* It's seen from above, so figures are spread over the whole surface. */}
      {children && (
        <div className="absolute inset-x-[12%] top-[10%] bottom-[22%]">{children}</div>
      )}
    </div>
  );
}

/** The hue at full strength: games dim the light in ways that would look off on a screen. */
function glow(color: number[]) {
  const brightest = Math.max(...color, 1);
  return `rgb(${color.map((part) => Math.round((part / brightest) * 255)).join(" ")})`;
}

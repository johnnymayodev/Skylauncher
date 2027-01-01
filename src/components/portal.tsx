import type { CSSProperties, ReactNode, Ref } from "react";
import type { PortalDesign } from "@/components/portal-design";
import { cn } from "@/lib/utils";

/**
 * A flat picture of the portal, for when the PC or phone can't show the 3D one. It's made
 * from the 3D model, and lit when the portal can be used. It's decorative: the text says the
 * same. `children` stand on top of it.
 */
export function Portal({
  design,
  lit,
  color,
  className,
  ref,
  children,
}: {
  design: PortalDesign;
  lit: boolean;
  /** The light's color, if a game has set one. */
  color?: [red: number, green: number, blue: number] | null;
  /** Can use `--portal-aspect`, which is the design's `aspect`. */
  className?: string;
  ref?: Ref<HTMLDivElement>;
  children?: ReactNode;
}) {
  const shape = `url("${design.light}")`;
  return (
    <div
      ref={ref}
      className={cn("relative aspect-(--portal-aspect)", className)}
      style={
        {
          "--portal-aspect": design.aspect,
          ...(color && { "--portal-light": glow(color) }),
        } as CSSProperties
      }
    >
      <img
        src={design.picture}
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
          backgroundImage: `${shape}, radial-gradient(${design.lamp ?? "circle"}, color-mix(in oklab, var(--portal-light), white ${design.lamp ? 60 : 0}%), var(--portal-light))`,
        }}
      />
      {/* It's seen from above, so figures are spread over the whole surface. */}
      {children && (
        <div className={cn("absolute", design.stand)}>{children}</div>
      )}
    </div>
  );
}

/** The hue at full strength: games dim the light in ways that would look off on a screen. */
function glow(color: number[]) {
  const brightest = Math.max(...color, 1);
  return `rgb(${color.map((part) => Math.round((part / brightest) * 255)).join(" ")})`;
}

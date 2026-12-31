import type { CSSProperties, ReactNode, Ref } from "react";
import original from "@/assets/portals/original.webp";
import originalLight from "@/assets/portals/original-light.webp";
import superchargers from "@/assets/portals/superchargers.webp";
import superchargersLight from "@/assets/portals/superchargers-light.webp";
import swapForce from "@/assets/portals/swap-force.webp";
import swapForceLight from "@/assets/portals/swap-force-light.webp";
import trapTeam from "@/assets/portals/trap-team.webp";
import trapTeamLight from "@/assets/portals/trap-team-light.webp";
import { cn } from "@/lib/utils";

type Look = {
  picture: string;
  /** The parts that light up, in gray, so that they can have any color. */
  light: string;
  /** Width divided by height. */
  aspect: number;
  /** Where figures stand: the sides, and where the front row's feet are. */
  stand: string;
  /** Whether the light is under the figures, so it's brightest in the middle. */
  litFromBelow: boolean;
};

/**
 * Made from the 3D model, for when the PC can't show that. It's seen from further up than
 * the others, so figures are spread over the whole surface.
 */
const ORIGINAL: Look = {
  picture: original,
  light: originalLight,
  aspect: 1000 / 937,
  stand: "inset-x-[12%] top-[10%] bottom-[22%]",
  litFromBelow: true,
};

/**
 * The portal that came with each game that has a picture of its own, by game ID as in
 * src-tauri/src/games.rs. The others show the original one.
 */
const LOOKS: Record<string, Look | undefined> = {
  SVX: {
    picture: swapForce,
    light: swapForceLight,
    aspect: 941 / 717,
    stand: "inset-x-[22%] top-0 bottom-[44%]",
    litFromBelow: true,
  },
  SK8: {
    picture: trapTeam,
    light: trapTeamLight,
    aspect: 921 / 668,
    stand: "inset-x-[22%] top-0 bottom-[64%]",
    litFromBelow: false,
  },
  SKN: {
    picture: superchargers,
    light: superchargersLight,
    aspect: 1012 / 400,
    stand: "right-[14%] left-[30%] top-0 bottom-[24%]",
    litFromBelow: false,
  },
};

/** Whether to show the portal from Spyro's Adventure, which there's a 3D model of. */
export function isOriginal(game: string | null) {
  return !LOOKS[game ?? ""];
}

/**
 * The portal that came with a game, or else the original one, lit when it can be used.
 * Its pictures are decorative: the text says the same. `children` stand on top of it.
 */
export function Portal({
  game,
  lit,
  color,
  className,
  ref,
  children,
}: {
  game: string | null;
  lit: boolean;
  /** The light's color, if a game has set one. */
  color?: [red: number, green: number, blue: number] | null;
  /** Can use `--portal-aspect`, the picture's width divided by its height. */
  className?: string;
  ref?: Ref<HTMLDivElement>;
  children?: ReactNode;
}) {
  const look = LOOKS[game ?? ""] ?? ORIGINAL;
  const shape = `url("${look.light}")`;
  return (
    <div
      ref={ref}
      className={cn("relative aspect-(--portal-aspect)", className)}
      style={
        {
          "--portal-aspect": look.aspect,
          ...(color && { "--portal-light": glow(color) }),
        } as CSSProperties
      }
    >
      <img
        src={look.picture}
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
          backgroundImage: `${shape}, radial-gradient(${
            look.litFromBelow
              ? "ellipse 44% 34% at 50% 36%, color-mix(in oklab, var(--portal-light), white 60%), var(--portal-light)"
              : "color-mix(in oklab, var(--portal-light), white 20%) 0 100%"
          })`,
        }}
      />
      {children && <div className={cn("absolute", look.stand)}>{children}</div>}
    </div>
  );
}

/** The hue at full strength: games dim the light in ways that would look off on a screen. */
function glow(color: number[]) {
  const brightest = Math.max(...color, 1);
  return `rgb(${color.map((part) => Math.round((part / brightest) * 255)).join(" ")})`;
}

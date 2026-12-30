import type { CSSProperties, ReactNode } from "react";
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
 * The portal that came with each game that there's a picture for, by game ID as in
 * src-tauri/src/games.rs.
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
 * The portal that came with a game, lit when it can be used, or a plain surface if
 * there's no picture of it. Decorative: the text says the same. `children` stand on it.
 */
export function Portal({
  game,
  lit,
  color,
  className,
  children,
}: {
  game: string | null;
  lit: boolean;
  /** The light's color, if a game has set one. */
  color?: [red: number, green: number, blue: number] | null;
  /** Can use `--portal-aspect`, the width divided by the height. */
  className?: string;
  children?: ReactNode;
}) {
  const look = LOOKS[game ?? ""];
  return (
    <div
      aria-hidden
      className={cn("relative aspect-(--portal-aspect)", className)}
      style={
        {
          "--portal-aspect": look?.aspect ?? 2,
          ...(color && { "--portal-light": glow(color) }),
        } as CSSProperties
      }
    >
      {look ? <Photo look={look} lit={lit} /> : <Plain lit={lit} />}
      {children && (
        <div className={cn("absolute", look?.stand ?? "inset-x-[18%] top-0 bottom-[18%]")}>
          {children}
        </div>
      )}
    </div>
  );
}

function Photo({ look, lit }: { look: Look; lit: boolean }) {
  const shape = `url("${look.light}")`;
  return (
    <>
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
    </>
  );
}

function Plain({ lit }: { lit: boolean }) {
  return (
    <div className="absolute inset-x-0 bottom-0 h-3/5 overflow-hidden rounded-[50%] border bg-muted">
      <div
        className={cn(
          "absolute inset-0 bg-(--portal-light) transition-opacity duration-700 motion-reduce:transition-none",
          lit ? "opacity-60" : "opacity-0",
        )}
      />
    </div>
  );
}

/** The hue at full strength: games dim the light in ways that would look off on a screen. */
function glow(color: number[]) {
  const brightest = Math.max(...color, 1);
  return `rgb(${color.map((part) => Math.round((part / brightest) * 255)).join(" ")})`;
}

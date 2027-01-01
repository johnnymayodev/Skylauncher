import original from "@/assets/portals/original.webp";
import originalLight from "@/assets/portals/original-light.webp";
import spyrosAdventure from "@/assets/portals/spyros-adventure.glb?url";
import trapTeamModel from "@/assets/portals/trap-team.glb?url";
import trapTeam from "@/assets/portals/trap-team.webp";
import trapTeamLight from "@/assets/portals/trap-team-light.webp";
import type { TrapSlot } from "@/lib/portal-scene";

/** What a portal looks like, in 3D and as the flat picture that's made from its model. */
export type PortalDesign = {
  model: string;
  picture: string;
  /** The parts that light up, in gray, so that they can have any color. */
  light: string;
  /** Where a lamp is so bright in the picture that it's almost white, if it has one in sight. */
  lamp?: string;
  /** The picture's width divided by its height. */
  aspect: number;
  /** Where the surface that figures stand on is in the picture. */
  stand: string;
  /** Where traps go, if it has a place for one. */
  trapSlot?: TrapSlot;
};

/** The one that came with Spyro's Adventure. */
const ORIGINAL: PortalDesign = {
  model: spyrosAdventure,
  picture: original,
  light: originalLight,
  lamp: "ellipse 44% 34% at 50% 36%",
  aspect: 1000 / 937,
  stand: "inset-x-[12%] top-[10%] bottom-[22%]",
};

/** The ones that came with other games, by game ID as in src-tauri/src/games.rs. */
const DESIGNS: Record<string, PortalDesign | undefined> = {
  SK8: {
    model: trapTeamModel,
    picture: trapTeam,
    light: trapTeamLight,
    aspect: 1000 / 1285,
    stand: "inset-x-[12%] top-[10%] bottom-[43%]",
    // From the middle of the six-sided hole in the model. All traps have the same stem, and
    // what's above it comes to rest at the edge of the hole.
    trapSlot: [-0.00006, -0.0029, 0.07486],
  },
};

/** The portal to show for a game, or the original one if it doesn't have its own. */
export function designFor(game: string | null) {
  return DESIGNS[game ?? ""] ?? ORIGINAL;
}

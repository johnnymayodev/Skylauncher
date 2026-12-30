import type { ReactNode } from "react";
import { Portal } from "@/components/portal";
import { cn } from "@/lib/utils";

/** A game's emblem on its own portal: lit and in color if Dolphin has the game. Decorative. */
export function GamePortal({
  id,
  found,
  className,
}: {
  id: string;
  found: boolean;
  className?: string;
}) {
  const game = games[id];
  return (
    <Portal
      lit={found}
      color={game?.light}
      className={cn(
        "transition-[filter,opacity] duration-700 motion-reduce:transition-none",
        !found && "opacity-50 grayscale",
        className,
      )}
    >
      {game?.emblem}
    </Portal>
  );
}

/** Draws the right half twice, the second time mirrored. Start at 199, or a seam shows. */
function Mirrored({ children }: { children: ReactNode }) {
  return (
    <>
      {children}
      <g transform="matrix(-1 0 0 1 400 0)">{children}</g>
    </>
  );
}

type Game = { light: [red: number, green: number, blue: number]; emblem: ReactNode };

/** By the IDs in src-tauri/src/games.rs. The emblems stand at the portal's center, 200 246. */
const games: Record<string, Game> = {
  // Spyro's Adventure: dragon wings around a gem.
  SSP: {
    light: [150, 84, 255],
    emblem: (
      <>
        <Mirrored>
          <path
            d="M200 128 262 66 356 34Q336 82 362 120 324 134 324 184 282 178 262 222 238 196 200 216z"
            fill="#ffb627"
          />
          <path d="M262 66 362 120Q324 134 324 184z" fill="#f28c18" />
          <path d="M262 66 262 222Q238 196 200 216V128z" fill="#d96f10" />
          <path
            d="M200 136 262 66 356 34M262 66 362 120M262 66 324 184M262 66V222"
            fill="none"
            stroke="#6d2bd9"
            strokeWidth="10"
            strokeLinejoin="round"
            strokeLinecap="round"
          />
        </Mirrored>
        <path d="M200 84 166 150 200 246z" fill="#a46bff" />
        <path d="M200 84 234 150 200 246z" fill="#6d2bd9" />
        <path d="M200 84 166 150 200 166 234 150z" fill="#d3b5ff" />
      </>
    ),
  },
  // Giants: a hulking stone figure.
  SKY: {
    light: [255, 122, 24],
    emblem: (
      <>
        <path d="M166 62 182 40H218L234 62 228 108H172z" fill="#ffb066" />
        <path d="M172 74H228L224 88H176z" fill="#5a2408" />
        <path d="M180 77H194V85H180zM206 77H220V85H206z" fill="#fff3c4" />
        <Mirrored>
          <path d="M202 188H252L262 250H208z" fill="#a8480f" />
          <path d="M199 92H252L286 118 262 200H199z" fill="#e8761f" />
          <path d="M244 78 296 84 324 122 306 148 254 128z" fill="#ffb066" />
          <path d="M290 140 316 136 338 190 334 238H288L282 196z" fill="#c95d14" />
          <path d="M282 196 338 190 334 238H288z" fill="#ffb066" />
        </Mirrored>
        <path d="M200 116 226 142 200 170 174 142z" fill="#fff3c4" />
      </>
    ),
  },
  // Swap Force: a figure whose halves come apart.
  SVX: {
    light: [20, 224, 176],
    emblem: (
      <>
        <g transform="rotate(-7 200 150)">
          <path d="M200 14 224 52 220 86H180L176 52z" fill="#7dffdc" />
          <path d="M182 58H218L212 72H188z" fill="#06483b" />
          <Mirrored>
            <path d="M199 90H246L236 150H199z" fill="#16b892" />
            <path d="M240 84 280 92 324 50 336 72 292 126 246 116z" fill="#7dffdc" />
          </Mirrored>
          <path d="M156 150H244L238 164H162z" fill="#0b7d64" />
        </g>
        <path
          d="M176 178H224"
          stroke="#fff"
          strokeWidth="6"
          strokeDasharray="8 12"
          strokeLinecap="round"
        />
        <g transform="translate(6)">
          <path d="M158 190H242L248 206H152z" fill="#a3350c" />
          <Mirrored>
            <path d="M204 206H248L262 238H214z" fill="#ff7a2f" />
            <path d="M212 232H264L280 254H212z" fill="#ffb27d" />
          </Mirrored>
        </g>
      </>
    ),
  },
  // Trap Team: trap crystals.
  SK8: {
    light: [255, 52, 72],
    emblem: (
      <>
        <Mirrored>
          <path d="M302 92 268 130 224 244 286 172z" fill="#ff6b7d" />
          <path d="M302 92 314 142 286 172z" fill="#ffb3bc" />
          <path d="M286 172 314 142 224 244z" fill="#a30f28" />
        </Mirrored>
        <path d="M200 16 146 88 200 108z" fill="#ffd9dd" />
        <path d="M200 16 254 88 200 108z" fill="#ff8b99" />
        <path d="M146 88 200 108V250z" fill="#ff3e55" />
        <path d="M254 88 200 108V250z" fill="#c4142f" />
      </>
    ),
  },
  // SuperChargers Racing: a race car, head on.
  SKN: {
    light: [40, 128, 255],
    emblem: (
      <>
        <Mirrored>
          <path d="M236 96H250V140H236z" fill="#0c3f94" />
          <path d="M199 74H306L314 60H326V110H306L300 98H199z" fill="#ff5a36" />
          <path d="M262 176H300V204H262z" fill="#0c3f94" />
          <path d="M292 142H330Q342 142 342 156V240Q342 254 330 254H292Q282 254 282 240V156Q282 142 292 142z" fill="#39435a" />
          <path d="M282 164H342V174H282zM282 192H342V202H282zM282 220H342V230H282z" fill="#161b28" />
          <path d="M199 112H236L262 168 276 232H199z" fill="#2f86ff" />
          <path d="M238 184 268 192 272 210 242 204z" fill="#fff3c4" />
        </Mirrored>
        <path d="M170 122H230L246 164H154z" fill="#c9e6ff" />
        <path d="M184 168H216L226 214H174z" fill="#ff5a36" />
        <path d="M150 218H250L262 246H138z" fill="#0c3f94" />
      </>
    ),
  },
};

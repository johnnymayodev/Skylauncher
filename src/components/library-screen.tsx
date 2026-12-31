import { Fragment, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import type { Dolphin, PlayResult } from "@/lib/dolphin";
import {
  useGameLibrary,
  type GameCovers,
  type GameLibrary,
  type LibraryGame,
} from "@/lib/library";
import type { PortalGames } from "@/lib/portal";
import { cn } from "@/lib/utils";

/** Every Skylanders game for Wii on a shelf, with the ones that Dolphin has in color. */
export function LibraryScreen({
  dolphin,
  dolphinOpen,
  runningGame,
  covers,
  portalGames,
  selected,
  onSelect,
  onPlayed,
}: {
  dolphin: Dolphin;
  dolphinOpen: boolean;
  runningGame: string | null;
  covers: GameCovers;
  /** `null` if there's no portal to use. */
  portalGames: PortalGames | null;
  /** The ID of the game the user chose last. */
  selected: string | null;
  onSelect: (id: string) => void;
  onPlayed: (id: string, result: PlayResult) => void;
}) {
  const { library, error } = useGameLibrary(dolphinOpen);

  if (!library) {
    return error && <Alert>{error}</Alert>;
  }

  const { games } = library;
  const game =
    games.find(({ id }) => id === selected) ?? games.find(({ found }) => found) ?? games[0];
  const portalGame = game.found && portalGames?.list?.find(({ id }) => id === game.id);
  const isPlaying = game.found && runningGame === game.id;
  const isStarting = dolphin.pending === "play" && dolphin.launchingGame === game.id;
  const problems = [error, dolphin.error, covers.error, portalGames?.error];

  return (
    <div className="flex min-h-full flex-col">
      {/* As wide as fits without the covers getting too tall for the window. */}
      <ul
        aria-label="Skylanders games"
        className="m-auto flex w-full items-end gap-5 py-6 max-md:overflow-x-auto max-md:px-2 md:max-w-[max(30rem,calc((100dvh-17rem)*2.4+5rem))]"
      >
        {games.map((each) => (
          <li
            key={each.id}
            className={cn(
              "min-w-0 basis-0 transition-[flex-grow] duration-250 max-md:shrink-0 motion-reduce:transition-none",
              each === game ? "grow-[1.8] max-md:basis-56" : "grow max-md:basis-36",
            )}
          >
            <GameCase
              game={each}
              cover={covers.picture(each.id)}
              selected={each === game}
              onSelect={() => onSelect(each.id)}
            />
          </li>
        ))}
      </ul>
      <section
        aria-labelledby="game-heading"
        className="flex flex-wrap items-center gap-x-6 gap-y-4 border-t pt-6"
      >
        <div className="flex-[1_1_17rem]">
          <h1 id="game-heading" className="text-3xl font-semibold">
            {game.name}
          </h1>
          <div className="mt-1 text-muted-foreground">
            {isPlaying ? (
              <p>Playing now</p>
            ) : game.found ? (
              <p>In Dolphin</p>
            ) : (
              <NotFound library={library} dolphinOpen={dolphinOpen} />
            )}
          </div>
          {problems.map((problem, at) => problem && <Alert key={at}>{problem}</Alert>)}
        </div>
        {portalGame && (
          <label className="flex items-center gap-3">
            <Switch
              checked={portalGame.usesPortal}
              // Keeps keyboard focus in place, unlike turning it off while saving.
              readOnly={portalGames?.busy}
              onCheckedChange={(checked) => void portalGames?.set(game.id, checked)}
            />
            Use the portal
          </label>
        )}
        <div className="flex flex-wrap gap-3">
          {covers.isOwn(game.id) && (
            <Button
              variant="ghost"
              disabled={covers.busy}
              onClick={() => void covers.reset(game.id)}
            >
              Reset cover
            </Button>
          )}
          <Button
            variant="secondary"
            disabled={covers.busy}
            onClick={() => void covers.choose(game.id)}
          >
            Change cover
          </Button>
          <Button
            variant={game.found ? "secondary" : "default"}
            onClick={dolphin.open}
            disabled={dolphin.pending !== null}
          >
            {dolphin.pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
          </Button>
          {game.found && (
            <Button
              onClick={async () => {
                const result = await dolphin.play(game.id);
                if (result) onPlayed(game.id, result);
              }}
              disabled={dolphin.pending !== null || portalGames?.busy}
            >
              {isStarting
                ? isPlaying
                  ? "Switching…"
                  : "Starting…"
                : isPlaying
                  ? "Switch to game"
                  : "Play"}
            </Button>
          )}
        </div>
      </section>
    </div>
  );
}

function GameCase({
  game: { name, found },
  cover,
  selected,
  onSelect,
}: {
  game: LibraryGame;
  cover: string | undefined;
  selected: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={found ? name : `${name}, not in Dolphin`}
      aria-pressed={selected}
      onClick={onSelect}
      className={cn(
        "@container relative block aspect-3/4 w-full overflow-hidden rounded-sm border text-left outline-offset-3 focus-visible:outline-3 focus-visible:outline-ring",
        selected ? "outline-3 outline-foreground" : "hover:outline-2 hover:outline-muted-foreground",
        found ? "bg-muted" : "text-muted-foreground",
      )}
    >
      {cover ? (
        <img
          src={cover}
          alt=""
          draggable={false}
          className={cn("size-full object-cover", !found && "opacity-45 grayscale")}
        />
      ) : (
        <span className="absolute inset-x-[8cqw] bottom-[8cqw] text-[10.5cqw] leading-tight font-semibold">
          {name}
        </span>
      )}
    </button>
  );
}

/** How to get a game to show up. */
function NotFound({
  library: { folders, unavailable },
  dolphinOpen,
}: {
  library: GameLibrary;
  dolphinOpen: boolean;
}) {
  return (
    <>
      {folders.length === 0 ? (
        <p>
          To add your games, open Dolphin, double-click its empty game list, and choose the
          folder with your games.
        </p>
      ) : (
        <p>
          Not in Dolphin's game folders:{" "}
          {folders.map((folder, at) => (
            <Fragment key={folder}>
              {at > 0 && ", "}
              <span className="text-foreground wrap-anywhere select-text">{folder}</span>
              {unavailable.includes(folder) && " (can't be opened)"}
            </Fragment>
          ))}
        </p>
      )}
      {/* Only while it's open, when a folder that was just added can still be missing. */}
      {dolphinOpen && (
        <p>Just added a folder in Dolphin? Its games show up here once you close Dolphin.</p>
      )}
    </>
  );
}

function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="mt-2 leading-relaxed text-destructive">
      {children}
    </p>
  );
}

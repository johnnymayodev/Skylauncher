import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type ComponentProps,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { Button } from "@/components/ui/button";
import type { Dolphin, PlayResult } from "@/lib/dolphin";
import {
  useGameLibrary,
  type GameCovers,
  type GameLibrary,
  type LibraryGame,
} from "@/lib/library";
import type { Driver } from "@/lib/portal";
import { cn } from "@/lib/utils";

/** Every Skylanders game for Wii on a shelf, with the ones that Dolphin has in color. */
export function LibraryScreen({
  dolphin,
  dolphinOpen,
  runningGame,
  lastGame,
  covers,
  missingPortal,
  onSetUpPortal,
  selected,
  onSelect,
  onPlayed,
}: {
  dolphin: Dolphin;
  dolphinOpen: boolean;
  /** In any copy of Dolphin, not only the one that Skylauncher uses. */
  runningGame: string | null;
  lastGame: string | null;
  covers: GameCovers;
  /** The portal's driver if it isn't ready, so figures won't work in games. */
  missingPortal: Driver | null;
  onSetUpPortal: () => void;
  /** The ID of the game the user chose last. */
  selected: string | null;
  onSelect: (id: string) => void;
  onPlayed: (id: string, result: PlayResult) => void;
}) {
  const { library, error, look } = useGameLibrary(dolphinOpen);

  if (!library) {
    return error ? (
      <LibraryError error={error} dolphin={dolphin} look={look} />
    ) : (
      <div className="animate-appear-late">
        <h1 className="text-3xl font-semibold">Library</h1>
        <p role="status" className="mt-1 text-muted-foreground">
          Looking for your games…
        </p>
      </div>
    );
  }

  const { games } = library;
  const game =
    games.find(({ id }) => id === selected) ??
    games.find(({ id }) => id === runningGame) ??
    games.find(({ id, found }) => found && id === lastGame) ??
    games.find(({ found }) => found) ??
    games[0];
  const noGames = selected === null && !games.some(({ found }) => found);
  const isPlaying = game.found && runningGame === game.id;
  const otherGame = !isPlaying && games.find(({ id }) => id === runningGame);
  const isStarting = dolphin.pending === "play" && dolphin.actionGame === game.id;
  const dolphinError =
    dolphin.actionGame === null || dolphin.actionGame === game.id ? dolphin.error : null;
  const problems = [error, dolphinError, covers.errorFor(game.id)];

  // Only one game can run at a time.
  const cantPlay = dolphin.pending !== null || Boolean(otherGame);

  const play = async ({ id, found }: LibraryGame) => {
    if (!found || dolphin.pending !== null || (runningGame && runningGame !== id)) return;
    const result = await dolphin.play(id);
    if (result) onPlayed(id, result);
    // The game may not be there anymore.
    else void look();
  };

  return (
    <div className="flex min-h-full flex-col">
      <Shelf
        games={games}
        selected={game}
        runningGame={runningGame}
        covers={covers}
        onSelect={onSelect}
        onPlay={play}
      />
      {/* Tall enough for most messages, so that the shelf stays in place. */}
      <section
        aria-labelledby="game-heading"
        className="flex min-h-38 flex-wrap max-lg:min-h-55 content-start items-start gap-x-6 gap-y-4 border-t pt-6"
      >
        <div className="flex-[1_1_17rem]">
          <h1 id="game-heading" className="text-3xl font-semibold">
            {noGames ? "Add your games" : game.name}
          </h1>
          <div className="mt-1 text-muted-foreground">
            {/* Always there, so that screen readers notice when it changes. */}
            <p role="status">
              {isPlaying
                ? "Playing now"
                : isStarting
                  ? "Starting in Dolphin…"
                  : game.found && otherGame
                    ? `${otherGame.name} is running. Close it first to play this.`
                    : game.found && !dolphinError && "Ready to play"}
            </p>
            {!game.found && (
              <NotFound library={library} dolphinOpen={dolphinOpen} anyGame={noGames} />
            )}
          </div>
          {game.found && missingPortal && (
            <MissingPortal driver={missingPortal} onSetUp={onSetUpPortal} />
          )}
          {problems.map((problem, at) => problem && <Alert key={at}>{problem}</Alert>)}
        </div>
        <div className="flex flex-col gap-2 md:ml-auto md:items-end">
          <div className="flex flex-wrap items-center gap-3">
            {game.found ? (
              <>
                <OpenDolphin dolphin={dolphin} variant="secondary" />
                <Button size="lg" onClick={() => void play(game)} disabled={cantPlay}>
                  {isStarting
                    ? isPlaying
                      ? "Switching…"
                      : "Starting…"
                    : isPlaying
                      ? "Switch to game"
                      : "Play"}
                </Button>
              </>
            ) : (
              <OpenDolphin dolphin={dolphin} size="lg" />
            )}
          </div>
          {!noGames && (
            <div className="flex gap-1">
              {covers.isOwn(game.id) && (
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={covers.busy}
                  onClick={() => void covers.reset(game.id)}
                >
                  Reset cover
                </Button>
              )}
              <Button
                variant="ghost"
                size="sm"
                disabled={covers.busy}
                onClick={() => void covers.choose(game.id)}
              >
                Change cover
              </Button>
            </div>
          )}
        </div>
      </section>
    </div>
  );
}

/** Shown while there's no list of games at all. */
function LibraryError({
  error,
  dolphin,
  look,
}: {
  error: string;
  dolphin: Dolphin;
  look: () => Promise<void>;
}) {
  const [trying, setTrying] = useState(false);
  const [triedAt, setTriedAt] = useState<string | null>(null);

  const tryAgain = async () => {
    setTrying(true);
    await look();
    setTrying(false);
    setTriedAt(new Date().toLocaleTimeString());
  };

  return (
    <>
      <h1 className="text-3xl font-semibold">Library</h1>
      <Alert>{error}</Alert>
      {dolphin.error && <Alert>{dolphin.error}</Alert>}
      <div className="mt-6 flex flex-wrap gap-3">
        <OpenDolphin dolphin={dolphin} />
        <Button variant="secondary" onClick={() => void tryAgain()} disabled={trying}>
          {trying ? "Trying again…" : "Try again"}
        </Button>
      </div>
      {/* Without this, a try that fails the same way looks like nothing happened. */}
      <p role="status" className="mt-3 text-sm text-muted-foreground">
        {triedAt && !trying && `Tried again at ${triedAt}. It still didn't work.`}
      </p>
    </>
  );
}

/** Says that figures won't work, so that the user doesn't find out in the game. */
function MissingPortal({ driver, onSetUp }: { driver: Driver; onSetUp: () => void }) {
  const { status } = driver;
  let message: string;
  let action = "Open Portal";

  switch (status?.state) {
    case "notInstalled":
      message = "Figures won't work until you set up the portal.";
      action = "Set up portal";
      break;
    case "changing":
      message =
        status.change === "install"
          ? "Figures won't work until the portal is set up."
          : "Figures won't work once the portal's driver is removed.";
      break;
    case "restartNeeded":
      message =
        status.change === "install"
          ? "Figures won't work until you restart your PC."
          : "Figures won't work, because the portal's driver was removed.";
      break;
    case "notResponding":
      message = "Figures won't work, because the portal's driver isn't responding.";
      break;
    default:
      message = "Figures may not work, because the portal couldn't be checked.";
  }

  return (
    <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-2">
      <p className="text-warning">{message}</p>
      <Button variant="secondary" size="sm" onClick={onSetUp}>
        {action}
      </Button>
    </div>
  );
}

function OpenDolphin({
  dolphin,
  ...props
}: { dolphin: Dolphin } & Pick<ComponentProps<typeof Button>, "variant" | "size">) {
  return (
    <Button onClick={dolphin.open} disabled={dolphin.pending !== null} {...props}>
      {dolphin.pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
    </Button>
  );
}

/** The games' cases. Tab goes to the selected one, and the arrow keys go between them. */
function Shelf({
  games,
  selected,
  runningGame,
  covers,
  onSelect,
  onPlay,
}: {
  games: LibraryGame[];
  selected: LibraryGame;
  runningGame: string | null;
  covers: GameCovers;
  onSelect: (id: string) => void;
  onPlay: (game: LibraryGame) => void;
}) {
  const list = useRef<HTMLUListElement>(null);

  // In a narrow window, the selected case can be out of view.
  const showSelected = () => {
    // Newer browsers return a promise here, which an effect can't.
    void list.current
      ?.querySelector("[aria-pressed=true]")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  };
  useEffect(showSelected, [selected.id]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const at = games.indexOf(selected);
    const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: games.length - 1 }[
      event.key
    ];
    if (to === undefined) return;
    event.preventDefault();
    if (!games[to]) return;
    onSelect(games[to].id);
    list.current?.querySelectorAll("button")[to].focus();
  };

  return (
    // As wide as fits without the covers getting too tall for the window. The space is above
    // it, so that its bottom edge stays in place while the cases change size.
    <ul
      ref={list}
      aria-label="Skylanders games"
      onKeyDown={onKeyDown}
      // It's only as wide as it gets after growing.
      onTransitionEnd={showSelected}
      className="mx-auto mt-auto flex w-full items-end gap-5 py-6 max-md:scroll-px-2 max-md:gap-3 max-md:overflow-x-auto max-md:px-2 md:max-w-[max(30rem,calc((100dvh-19rem)*2+5rem))]"
    >
      {games.map((game) => (
        <li
          key={game.id}
          className={cn(
            "min-w-0 basis-0 transition-[flex-grow] duration-250 motion-reduce:transition-none",
            game === selected ? "grow-[2.4] max-md:min-w-44" : "grow max-md:min-w-24",
          )}
        >
          <GameCase
            game={game}
            cover={covers.picture(game.id)}
            selected={game === selected}
            playing={game.id === runningGame}
            onSelect={() => onSelect(game.id)}
            onPlay={() => onPlay(game)}
          />
        </li>
      ))}
    </ul>
  );
}

function GameCase({
  game: { name, found },
  cover,
  selected,
  playing,
  onSelect,
  onPlay,
}: {
  game: LibraryGame;
  cover: string | undefined;
  selected: boolean;
  playing: boolean;
  onSelect: () => void;
  onPlay: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={`${name}${found ? "" : ", not in Dolphin"}${playing ? ", playing now" : ""}`}
      aria-pressed={selected}
      tabIndex={selected ? 0 : -1}
      title={name}
      onClick={onSelect}
      onDoubleClick={onPlay}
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
          className={cn("size-full object-cover", !found && "opacity-60 grayscale")}
        />
      ) : (
        <span className="absolute inset-x-[8cqw] bottom-[8cqw] text-[10.5cqw] leading-tight font-semibold">
          {name}
        </span>
      )}
      {playing && (
        <span className="absolute top-2 left-2 rounded-sm bg-primary px-2 py-1 text-xs font-semibold text-primary-foreground">
          Playing
        </span>
      )}
    </button>
  );
}

/** How to get a game to show up. */
function NotFound({
  library: { folders, unavailable },
  dolphinOpen,
  anyGame,
}: {
  library: GameLibrary;
  dolphinOpen: boolean;
  /** Whether it's about all games, not only the selected one. */
  anyGame: boolean;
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
          {anyGame
            ? "Add the folder with your games in Dolphin's settings, or put them in one that's already there:"
            : "Add its folder in Dolphin's settings, or put your copy in one that's already there:"}{" "}
          {folders.map((folder, at) => (
            <Fragment key={folder}>
              {at > 0 && ", "}
              <span className="text-foreground wrap-anywhere select-text">{folder}</span>
              {unavailable.includes(folder) && " (can't be opened)"}
            </Fragment>
          ))}
        </p>
      )}
      {unavailable.length > 0 && (
        <p>If a folder that can't be opened is on another drive, connect that drive.</p>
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

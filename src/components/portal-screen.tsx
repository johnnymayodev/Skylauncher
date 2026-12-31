import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { useCallback, useRef, useState, type ReactNode, type RefObject } from "react";
import { FigurePicture } from "@/components/figure-picture";
import { isOriginal, Portal } from "@/components/portal";
import { Portal3D } from "@/components/portal-3d";
import { Button } from "@/components/ui/button";
import type { Dolphin, RunningDolphin } from "@/lib/dolphin";
import {
  useFigureLibrary,
  type FigureFile,
  type FigurePictures,
  type PlacedFigure,
  type PortalGames,
  type PortalState,
  type SkylauncherPortal,
} from "@/lib/portal";
import { cn } from "@/lib/utils";

const either = new Intl.ListFormat("en", { type: "disjunction" });

/** Where figures are placed on, swapped on and removed from the portal. */
export function PortalScreen({
  portal,
  pictures,
  dolphin,
  running,
  playing,
  games,
  onChooseGames,
  locked,
}: {
  portal: SkylauncherPortal;
  pictures: FigurePictures;
  dolphin: Dolphin;
  running: RunningDolphin | null;
  /** The game whose portal to show. */
  playing: string | null;
  games: PortalGames;
  onChooseGames: () => void;
  /** Whether Windows asks for permission each time the portal is plugged in. */
  locked: boolean;
}) {
  const { state, busy, error } = portal;
  const figures = useFigureLibrary();
  const [swappingSlot, setSwappingSlot] = useState<number | null>(null);
  const [only2D, setOnly2D] = useState(false);
  const use2D = useCallback(() => setOnly2D(true), []);
  const heading = useRef<HTMLHeadingElement>(null);
  const searchBox = useRef<HTMLInputElement>(null);

  if (!state) {
    return error && <Alert>{error}</Alert>;
  }

  // Looked up each time, so removing the figure also ends the swap.
  const swapping = state.figures.find(({ slot }) => slot === swappingSlot);
  const placed = new Set(state.figures.map(({ id }) => id));

  const choose = async (id: string) => {
    if (!swapping) {
      await portal.place(id);
    } else if (await portal.swap(swapping.slot, id)) {
      setSwappingSlot(null);
    }
  };

  return (
    <div className="grid gap-x-10 gap-y-10 md:h-full md:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] md:grid-rows-[minmax(0,1fr)]">
      <section
        aria-labelledby="portal-heading"
        className="flex min-h-0 flex-col md:-m-1 md:overflow-y-auto md:p-1"
      >
        <div className="flex items-start justify-between gap-4">
          <h1
            id="portal-heading"
            ref={heading}
            tabIndex={-1}
            className="text-3xl font-semibold tracking-tight outline-none"
          >
            Portal
          </h1>
          {state.connection === "connected" ? (
            <Button variant="secondary" onClick={portal.unplug} disabled={busy}>
              Unplug
            </Button>
          ) : (
            <Button onClick={portal.plugIn} disabled={state.connection === "connecting" || busy}>
              Plug in
            </Button>
          )}
        </div>
        <Connection
          state={state}
          locked={locked}
          game={games.list?.find(({ id }) => id === running?.game)?.name}
        >
          <NoGame dolphin={dolphin} isOpen={running?.open} games={games} onChooseGames={onChooseGames} />
        </Connection>
        {(error ?? state.saveError) && <Alert>{error ?? state.saveError}</Alert>}

        {/* As big as fits, whichever of the width and the height runs out first. */}
        <div className="@container-size my-4 grid min-h-56 flex-1 place-items-center max-md:h-72 max-md:flex-none">
          {isOriginal(playing) && !only2D ? (
            <Portal3D
              lit={state.connection === "connected"}
              color={state.light}
              figures={state.figures}
              pictures={pictures}
              onFail={use2D}
              className="size-full"
            />
          ) : (
            <Portal
              game={playing}
              lit={state.connection === "connected"}
              color={state.light}
              className="w-[min(100cqw,100cqh*var(--portal-aspect),56rem)]"
            >
              <Standing
                figures={state.figures}
                pictures={pictures}
                fromAbove={isOriginal(playing)}
              />
            </Portal>
          )}
        </div>

        {state.figures.length > 0 ? (
          <ul aria-label="On the portal" className="divide-y border-t">
            {state.figures.map(({ slot, name }) => (
              <li key={slot} className="flex items-center gap-1 py-1.5">
                <span className="mr-auto min-w-0 font-medium wrap-anywhere">{name}</span>
                <Button
                  variant="ghost"
                  aria-label={`Swap ${name}`}
                  aria-pressed={slot === swappingSlot}
                  className="aria-pressed:bg-muted aria-pressed:text-foreground"
                  disabled={busy}
                  onClick={() => {
                    setSwappingSlot(slot === swappingSlot ? null : slot);
                    searchBox.current?.focus();
                  }}
                >
                  Swap
                </Button>
                <Button
                  variant="ghost"
                  aria-label={`Remove ${name}`}
                  disabled={busy}
                  onClick={async () => {
                    // The button is about to disappear, so focus moves somewhere useful.
                    if (await portal.remove(slot)) heading.current?.focus();
                  }}
                >
                  Remove
                </Button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="border-t pt-3 text-muted-foreground">No figures on the portal.</p>
        )}
      </section>

      <section
        aria-labelledby="figures-heading"
        className="flex min-h-0 flex-col md:border-l md:pl-10"
      >
        <div className="flex min-h-10 flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <h2 id="figures-heading" className="text-xl font-semibold wrap-anywhere">
            {swapping ? `Swap ${swapping.name} for…` : "Your figures"}
          </h2>
          {swapping ? (
            <Button variant="secondary" onClick={() => setSwappingSlot(null)}>
              Cancel
            </Button>
          ) : (
            figures.library?.state === "ready" && (
              <Button variant="ghost" onClick={figures.chooseFolder}>
                Change folder
              </Button>
            )
          )}
        </div>
        {figures.error && <Alert>{figures.error}</Alert>}
        {figures.library?.state === "noFolder" && (
          <ChooseFolder onChoose={figures.chooseFolder}>
            Choose the folder with your figure files. They end in .sky, and folders
            inside it count too. Games save progress to these files, so keep a backup.
          </ChooseFolder>
        )}
        {figures.library?.state === "unavailable" && (
          <ChooseFolder onChoose={figures.chooseFolder}>
            Your figures folder can't be opened:{" "}
            <span className="text-foreground wrap-anywhere select-text">
              {figures.library.folder}
            </span>
            . Reconnect its drive, or choose another folder.
          </ChooseFolder>
        )}
        {figures.library?.state === "ready" &&
          (figures.library.figures.length === 0 ? (
            <p className="mt-3 leading-relaxed text-muted-foreground">
              There are no .sky files in{" "}
              <span className="text-foreground wrap-anywhere select-text">
                {figures.library.folder}
              </span>
              . Add some, or choose another folder.
            </p>
          ) : (
            <Figures
              figures={figures.library.figures}
              pictures={pictures}
              placed={placed}
              action={swapping ? "Swap in" : "Place"}
              busy={busy}
              searchBox={searchBox}
              onChoose={choose}
            />
          ))}
      </section>
    </div>
  );
}

/** Up to how many figures, and how wide the whole ones and the round ones are then. */
const SIZES = [
  { count: 1, whole: "w-[78%]", round: "w-[29%]" },
  { count: 2, whole: "w-[48%]", round: "w-[29%]" },
  { count: 3, whole: "w-[32%]", round: "w-[24%]" },
  { count: 8, whole: "w-[23%]", round: "w-[20%]" },
  { count: Infinity, whole: "w-[13%]", round: "w-[11%]" },
];

/**
 * The same for a portal that's seen from above, which has room for more rows. Most pictures
 * of whole figures have empty space at the top, so those go up a bit.
 */
const SIZES_FROM_ABOVE = [
  { count: 1, whole: "-mt-[30%] w-[78%]", round: "w-[50%]" },
  { count: 2, whole: "-mt-[6%] w-[48%]", round: "w-[44%]" },
  { count: 4, whole: "-mt-[6%] w-[44%]", round: "w-[35%]" },
  { count: 6, whole: "-mt-[6%] w-[32%]", round: "w-[28%]" },
  { count: 9, whole: "-mt-[6%] w-[29%]", round: "w-[24%]" },
  { count: Infinity, whole: "-mt-[6%] w-[22%]", round: "w-[19%]" },
];

/** The figures on the portal, in rows. They get smaller as it fills up. */
function Standing({
  figures,
  pictures,
  fromAbove,
}: {
  figures: PlacedFigure[];
  pictures: FigurePictures;
  /** Whether the portal is seen from above, so they go all over it. */
  fromAbove: boolean;
}) {
  const size = (fromAbove ? SIZES_FROM_ABOVE : SIZES).find(
    ({ count }) => figures.length <= count,
  );
  return (
    <div
      className={cn(
        "flex size-full flex-wrap items-end justify-center gap-[1.5%] *:shrink-0",
        fromAbove ? "content-center" : "content-end",
      )}
    >
      {figures.map((figure) => {
        const { slot, id, name } = figure;
        const picture = pictures(figure);
        return (
          <div
            key={`${slot} ${id}`}
            className={cn(
              picture?.whole ? size?.whole : size?.round,
              "relative transition duration-300 motion-reduce:transition-none starting:-translate-y-1/3 starting:opacity-0",
            )}
          >
            <span className={cn(
                "absolute inset-x-[12%] rounded-[50%] bg-black/45 blur-[3px]",
                picture?.whole ? "-bottom-[4%] h-[14%]" : "-bottom-[7%] h-[16%]",
              )} />
            <FigurePicture
              name={name}
              picture={picture}
              className="relative"
              wholeClassName="object-bottom"
              roundClassName="border-[0.14rem] border-white bg-neutral-800 text-white"
            />
          </div>
        );
      })}
    </div>
  );
}

function Connection({
  state,
  locked,
  game,
  children,
}: {
  state: PortalState;
  locked: boolean;
  /** The name of the game that's running, if it's known. */
  game: string | undefined;
  /** Shown while it's plugged in and no game is using it. */
  children: ReactNode;
}) {
  if (state.connection === "connected") {
    return state.inGame ? (
      <p role="status" className="mt-1 leading-relaxed text-muted-foreground">
        {game ?? "A game"} is using the portal.
      </p>
    ) : (
      children
    );
  }
  return (
    <>
      <p role="status" className="mt-1 leading-relaxed text-muted-foreground">
        {state.connection !== "connecting"
          ? "Not plugged in, so games can't see it."
          : locked
            ? "Choose Yes when Windows asks for permission."
            : "Plugging in…"}
      </p>
      {state.problem && <Alert>{state.problem}</Alert>}
      {locked && (
        <p className="mt-3 text-sm leading-relaxed text-muted-foreground">
          Another program on this PC has locked the portal's driver, so Windows asks for
          permission each time you plug in. The prompt names Cloudyne Systems, the company
          that signs the driver.
        </p>
      )}
    </>
  );
}

/** Gets from a plugged-in portal to a game that uses it. */
function NoGame({
  dolphin,
  isOpen,
  games,
  onChooseGames,
}: {
  dolphin: Dolphin;
  /** `undefined` until it's known. */
  isOpen: boolean | undefined;
  games: PortalGames;
  onChooseGames: () => void;
}) {
  const opening = dolphin.pending === "open";
  if (!games.list) {
    return (
      <>
        <p role="status" className="mt-1 leading-relaxed text-muted-foreground">
          Plugged in.
        </p>
        {games.error && <Alert>{games.error}</Alert>}
      </>
    );
  }
  const names = games.list.filter((game) => game.usesPortal).map((game) => game.name);
  if (names.length === 0) {
    return (
      <>
        <p role="status" className="mt-1 leading-relaxed text-muted-foreground">
          Plugged in, but none of your games use it yet.
        </p>
        <Button className="mt-4 self-start" onClick={onChooseGames}>
          Choose games
        </Button>
      </>
    );
  }
  return (
    <>
      <p role="status" className="mt-1 leading-relaxed text-muted-foreground">
        Plugged in. Start {either.format(names)} in Dolphin.
      </p>
      {isOpen && (
        <p className="mt-1 leading-relaxed text-muted-foreground">
          Already playing? Restart the game if you only just turned on the portal for it, or
          if you loaded a save state.
        </p>
      )}
      {dolphin.error && <Alert>{dolphin.error}</Alert>}
      <div className="mt-4 flex flex-wrap gap-3">
        {(isOpen === false || opening) && (
          <Button onClick={dolphin.open} disabled={dolphin.pending !== null}>
            {opening ? "Opening Dolphin…" : "Open Dolphin"}
          </Button>
        )}
        <Button variant="secondary" onClick={onChooseGames}>
          Choose games
        </Button>
      </div>
    </>
  );
}

/** Every figure in the folder, with a search box and a filter for the folders inside it. */
function Figures({
  figures,
  pictures,
  placed,
  action,
  busy,
  searchBox,
  onChoose,
}: {
  figures: FigureFile[];
  pictures: FigurePictures;
  placed: Set<string>;
  action: "Place" | "Swap in";
  busy: boolean;
  searchBox: RefObject<HTMLInputElement | null>;
  onChoose: (id: string) => void;
}) {
  const [search, setSearch] = useState("");
  const [chosenFolder, setFolder] = useState<string | null>(null);
  // Collections are often sorted by game and then by element. The games are enough here.
  const folders = [...new Set(figures.flatMap(({ group }) => group?.split(" / ")[0] ?? []))];
  // The folder may have been renamed since it was chosen.
  const folder = chosenFolder !== null && folders.includes(chosenFolder) ? chosenFolder : null;
  const wanted = search.trim().toLowerCase();
  const matches = (text: string | null) => text?.toLowerCase().includes(wanted) ?? false;
  const found = figures
    .filter(
      ({ name, group }) =>
        (folder === null || group?.split(" / ")[0] === folder) &&
        matches(`${name} ${group ?? ""}`),
    )
    // Names first: "spyro" also finds everyone in the folder of Spyro's Adventure.
    .sort((a, b) => Number(matches(b.name)) - Number(matches(a.name)));

  return (
    <>
      <div className="mt-3 flex flex-wrap gap-2">
        <input
          ref={searchBox}
          type="search"
          aria-label="Search your figures"
          placeholder="Search"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          className="h-10 min-w-0 flex-[1_1_12rem] rounded-md border bg-transparent px-3 text-sm outline-none placeholder:text-muted-foreground focus-visible:ring-3 focus-visible:ring-ring"
        />
        {folders.length > 1 &&
          folders.map((name) => (
            <Button
              key={name}
              variant="secondary"
              aria-pressed={name === folder}
              className="aria-pressed:bg-foreground aria-pressed:text-background"
              onClick={() => setFolder(name === folder ? null : name)}
            >
              {name}
            </Button>
          ))}
      </div>
      {found.length === 0 ? (
        <p className="mt-4 text-muted-foreground">
          {wanted ? `No figures match "${search.trim()}".` : "No figures here."}
        </p>
      ) : (
        // The padding leaves room for the outlines, which scrolling would cut off.
        <ul className="-mx-1.5 mt-3 grid grid-cols-[repeat(auto-fill,minmax(7rem,1fr))] content-start gap-x-2 gap-y-3 p-1.5 md:min-h-0 md:flex-1 md:overflow-y-auto">
          {found.map((figure) => {
            const { id, name, group, usable } = figure;
            const isPlaced = placed.has(id);
            const status = !usable ? "Not a figure file" : isPlaced ? "On the portal" : null;
            return (
              <li key={id}>
                <ButtonPrimitive
                  focusableWhenDisabled
                  aria-label={status ? `${name}: ${status}` : `${action} ${name}`}
                  disabled={busy || status !== null}
                  onClick={() => onChoose(id)}
                  className="group flex size-full flex-col items-center rounded-md p-2 text-center outline-none select-none hover:not-aria-disabled:bg-muted focus-visible:ring-3 focus-visible:ring-ring"
                >
                  <FigurePicture
                    name={name}
                    picture={usable ? pictures(figure) : undefined}
                    className={cn(
                      "w-full max-w-28",
                      isPlaced && "rounded-md outline-2 outline-offset-2 outline-primary",
                      !usable && "opacity-50",
                    )}
                    roundClassName="rounded-full group-hover:group-not-aria-disabled:bg-background"
                  />
                  <span className="mt-2 text-sm leading-snug font-medium wrap-anywhere">
                    {name}
                  </span>
                  {(status ?? group) && (
                    <span
                      className={cn(
                        "text-xs leading-snug wrap-anywhere",
                        isPlaced ? "text-primary" : "text-muted-foreground",
                      )}
                    >
                      {status ?? group}
                    </span>
                  )}
                </ButtonPrimitive>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}

function ChooseFolder({ onChoose, children }: { onChoose: () => void; children: ReactNode }) {
  return (
    <>
      <p className="mt-3 max-w-xl leading-relaxed text-muted-foreground">{children}</p>
      <Button className="mt-6" onClick={onChoose}>
        Choose folder
      </Button>
    </>
  );
}

function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="mt-4 leading-relaxed text-destructive">
      {children}
    </p>
  );
}

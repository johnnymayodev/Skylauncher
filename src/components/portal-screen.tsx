import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { Menu } from "@base-ui/react/menu";
import { useCallback, useRef, useState, type ReactNode, type RefObject } from "react";
import { AddFigures, describeImport } from "@/components/add-figures";
import { FigureButton } from "@/components/figure-button";
import {
  Dragged,
  preview,
  useFigureDrag,
  type Bounded,
  type Grab,
  type ShownFigure,
} from "@/components/figure-drag";
import { FigurePicture } from "@/components/figure-picture";
import { CompanionDialog } from "@/components/companion-dialog";
import { isOriginal, Portal } from "@/components/portal";
import { Portal3D } from "@/components/portal-3d";
import { Button } from "@/components/ui/button";
import type { Dolphin, RunningDolphin } from "@/lib/dolphin";
import {
  useFigureCatalog,
  useFigureLibrary,
  type FigureFile,
  type FigurePictures,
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
  const catalog = useFigureCatalog();
  const [swappingSlot, setSwappingSlot] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState<FigureFile | null>(null);
  const [figureActionBusy, setFigureActionBusy] = useState(false);
  const [figureNotice, setFigureNotice] = useState<string | null>(null);
  const [figureError, setFigureError] = useState<string | null>(null);
  const [only2D, setOnly2D] = useState(false);
  const use2D = useCallback(() => setOnly2D(true), []);
  const heading = useRef<HTMLHeadingElement>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  const portalBox = useRef<Bounded>(null);

  // Looked up each time, so removing the figure also ends the swap.
  const swapping = state?.figures.find(({ slot }) => slot === swappingSlot);
  const choose = async (id: string) => {
    if (!swapping) return portal.place(id);
    const worked = await portal.swap(swapping.slot, id);
    if (worked) setSwappingSlot(null);
    return worked;
  };
  const { drag, picture, grab } = useFigureDrag({
    portal: portalBox,
    placed: state?.figures ?? [],
    onDrop: ({ id, slot }) => (slot === null ? choose(id) : portal.remove(slot)),
  });

  if (!state) {
    return error && <Alert>{error}</Alert>;
  }

  const shown = preview(state.figures, drag, swapping?.slot);
  const locksFigures = busy || swapping !== undefined || drag !== null;
  const placed = new Map(state.figures.map(({ id, slot }) => [id, slot]));
  // Figures stay on the portal when the folder changes, and those have no card to click.
  const inFolder = figures.library?.state === "ready" ? figures.library.figures : [];
  const withoutCard =
    figures.library || figures.error
      ? state.figures.filter((figure) => !inFolder.some(({ id }) => id === figure.id))
      : [];
  const owned = new Map<string, number>();
  let usableCount = 0;
  if (figures.library?.state === "ready") {
    for (const figure of figures.library.figures) {
      if (figure.usable) {
        usableCount += 1;
        if (figure.model) {
          owned.set(figure.model, (owned.get(figure.model) ?? 0) + 1);
        }
      }
    }
  }

  const importDirect = async () => {
    setFigureActionBusy(true);
    setFigureNotice(null);
    setFigureError(null);
    try {
      const result = await figures.importFigures();
      if (!result) return;
      const summary = describeImport(result);
      setFigureNotice(summary.notice);
      setFigureError(summary.warning);
    } catch (cause) {
      setFigureError(String(cause));
    } finally {
      setFigureActionBusy(false);
    }
  };

  const exportOne = async (id: string) => {
    setFigureActionBusy(true);
    setFigureNotice(null);
    setFigureError(null);
    try {
      const fileName = await figures.exportFigure(id);
      if (fileName) setFigureNotice(`Exported ${fileName}.`);
    } catch (cause) {
      setFigureError(String(cause));
    } finally {
      setFigureActionBusy(false);
    }
  };

  const exportAll = async () => {
    setFigureActionBusy(true);
    setFigureNotice(null);
    setFigureError(null);
    try {
      const result = await figures.exportAllFigures();
      if (result) {
        setFigureNotice(
          `Exported ${result.exported} ${result.exported === 1 ? "figure" : "figures"}.`,
        );
      }
    } catch (cause) {
      setFigureError(String(cause));
    } finally {
      setFigureActionBusy(false);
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
          <div className="flex flex-wrap justify-end gap-2">
            <CompanionDialog />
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
              ref={portalBox}
              lit={state.connection === "connected"}
              color={state.light}
              figures={shown}
              pictures={pictures}
              swappingSlot={swapping?.slot}
              disabled={locksFigures}
              searchBox={searchBox}
              onSwap={setSwappingSlot}
              onTakeOff={(slot) => void portal.remove(slot)}
              onGrab={grab}
              onFail={use2D}
              className="size-full"
            />
          ) : (
            <Portal
              ref={(element) => {
                portalBox.current = element;
              }}
              game={playing}
              lit={state.connection === "connected"}
              color={state.light}
              className="w-[min(100cqw,100cqh*var(--portal-aspect),56rem)]"
            >
              <Standing
                figures={shown}
                pictures={pictures}
                fromAbove={isOriginal(playing)}
                swappingSlot={swapping?.slot}
                disabled={locksFigures}
                searchBox={searchBox}
                onSwap={setSwappingSlot}
                onTakeOff={async (slot) => {
                  // Its button is about to disappear, so focus moves somewhere useful.
                  if (await portal.remove(slot)) heading.current?.focus();
                }}
                onGrab={grab}
              />
            </Portal>
          )}
        </div>

        {withoutCard.length > 0 && (
          <>
            <h2 id="without-card" className="border-t pt-3 text-sm text-muted-foreground">
              On the portal, but not in your figures folder
            </h2>
            <ul aria-labelledby="without-card">
              {withoutCard.map(({ slot, name }) => (
                <li key={slot} className="flex items-center gap-1 py-1.5">
                  <span className="mr-auto min-w-0 font-medium wrap-anywhere">{name}</span>
                  <Button
                    variant="ghost"
                    aria-label={`Remove ${name} from the portal`}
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
          </>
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
            figures.library?.state === "ready" &&
            figures.library.figures.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5">
                <Button variant="secondary" onClick={() => setAdding(true)}>
                  Add figures
                </Button>
                <Menu.Root>
                  <Menu.Trigger
                    render={
                      <Button
                        variant="ghost"
                        aria-label="Collection options"
                        disabled={figures.busy || figureActionBusy}
                        className="px-2.5"
                      />
                    }
                  >
                    <MoreIcon />
                  </Menu.Trigger>
                  <Menu.Portal>
                    <Menu.Positioner align="end" sideOffset={6}>
                      <Menu.Popup className={MENU_POPUP_CLASS}>
                        <Menu.Item
                          className={MENU_ITEM_CLASS}
                          onClick={() => void importDirect()}
                        >
                          Import .sky files
                        </Menu.Item>
                        <Menu.Item
                          className={MENU_ITEM_CLASS}
                          disabled={usableCount === 0}
                          onClick={() => void exportAll()}
                        >
                          Export all figures
                        </Menu.Item>
                        <Menu.Separator className="my-1 h-px bg-border" />
                        <Menu.Item
                          className={MENU_ITEM_CLASS}
                          onClick={() => void figures.chooseFolder()}
                        >
                          Change folder
                        </Menu.Item>
                        {!figures.library.isDefault && (
                          <Menu.Item
                            className={MENU_ITEM_CLASS}
                            onClick={() => void figures.resetFolder()}
                          >
                            Use default folder
                          </Menu.Item>
                        )}
                      </Menu.Popup>
                    </Menu.Positioner>
                  </Menu.Portal>
                </Menu.Root>
              </div>
            )
          )}
        </div>
        {(figures.error ?? figureError) && <Alert>{figures.error ?? figureError}</Alert>}
        {figureNotice && (
          <p role="status" className="mt-3 text-sm text-muted-foreground">
            {figureNotice}
          </p>
        )}
        {figures.library?.state === "unavailable" && (
          <>
            <p className="mt-3 max-w-xl leading-relaxed text-muted-foreground">
              Your figures folder can't be opened:{" "}
              <span className="text-foreground wrap-anywhere select-text">
                {figures.library.folder}
              </span>
              . Reconnect its drive, choose another folder, or use Skylauncher's default folder.
            </p>
            <div className="mt-6 flex flex-wrap gap-3">
              <Button onClick={figures.chooseFolder} disabled={figures.busy}>
                Choose folder
              </Button>
              <Button
                variant="secondary"
                onClick={figures.resetFolder}
                disabled={figures.busy}
              >
                Use default folder
              </Button>
            </div>
          </>
        )}
        {figures.library?.state === "ready" && (
          <>
            {figures.library.figures.length === 0 ? (
              <>
                <p className="mt-3 max-w-xl leading-relaxed text-muted-foreground">
                  No figures in{" "}
                  <span className="text-foreground wrap-anywhere select-text">
                    {figures.library.folder}
                  </span>{" "}
                  yet. Add Spyro's Adventure figures, import .sky files you already have, or
                  choose another folder. Games save progress to these files, so keep a backup.
                </p>
                <div className="mt-6 flex flex-wrap gap-3">
                  <Button onClick={() => setAdding(true)}>Add figures</Button>
                  <Button
                    variant="secondary"
                    disabled={figures.busy || figureActionBusy}
                    onClick={() => void importDirect()}
                  >
                    Import .sky files
                  </Button>
                  <Button
                    variant="ghost"
                    disabled={figures.busy || figureActionBusy}
                    onClick={figures.chooseFolder}
                  >
                    Choose folder
                  </Button>
                </div>
              </>
            ) : (
              <Figures
                figures={figures.library.figures}
                pictures={pictures}
                placed={placed}
                swapping={swapping !== undefined}
                busy={busy || drag !== null}
                manageable={!figureActionBusy}
                searchBox={searchBox}
                onChoose={choose}
                onSwap={setSwappingSlot}
                onTakeOff={(slot) => void portal.remove(slot)}
                onGrab={grab}
                onExport={(id) => void exportOne(id)}
                onRemove={setRemoving}
              />
            )}
            <AddFigures
              open={adding}
              onOpenChange={(next) => {
                if (next) {
                  setFigureNotice(null);
                  setFigureError(null);
                }
                setAdding(next);
              }}
              catalog={catalog.figures}
              catalogError={catalog.error}
              owned={owned}
              pictures={pictures}
              onCreate={figures.createFigure}
              onImport={figures.importFigures}
            />
            <RemoveFigureDialog
              figure={removing}
              onClose={() => setRemoving(null)}
              onExport={figures.exportFigure}
              onConfirm={async (figure) => {
                await figures.deleteFigure(figure.id);
                setFigureNotice(`Removed ${figure.name} from your collection.`);
                setFigureError(null);
                setRemoving(null);
              }}
            />
          </>
        )}
      </section>

      {drag && !drag.isDropped && <Dragged drag={drag} ref={picture} pictures={pictures} />}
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
export function Standing({
  figures,
  pictures,
  fromAbove,
  swappingSlot,
  disabled,
  searchBox,
  onSwap,
  onTakeOff,
  onGrab,
}: {
  figures: ShownFigure[];
  pictures: FigurePictures;
  /** Whether the portal is seen from above, so they go all over it. */
  fromAbove: boolean;
  /** The slot of the figure that's being swapped, which stays outlined. */
  swappingSlot: number | undefined;
  disabled: boolean;
  searchBox: RefObject<HTMLInputElement | null>;
  onSwap: (slot: number) => void;
  onTakeOff: (slot: number) => void;
  onGrab: Grab;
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
      <SpotFilter />
      {figures.map(({ isPreview, ...figure }) => {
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
                isPreview && "hidden",
              )} />
            <FigureButton
              name={name}
              label={`${name}: Swap or remove`}
              disabled={disabled}
              isPlaced
              searchBox={searchBox}
              onSwap={() => onSwap(slot)}
              onTakeOff={() => onTakeOff(slot)}
              onGrab={(event, onStart) => onGrab(event, figure, onStart)}
              className={cn(
                "relative block w-full cursor-pointer touch-pan-y outline-none select-none focus-visible:ring-3 focus-visible:ring-ring aria-disabled:cursor-default hover:not-aria-disabled:figure-outline data-popup-open:figure-outline",
                slot === swappingSlot && "figure-outline",
                isPreview && "[filter:url(#figure-spot)]",
                picture?.whole ? "rounded-md" : "rounded-full",
              )}
            >
              <FigurePicture
                name={name}
                picture={picture}
                wholeClassName="object-bottom"
                roundClassName="border-[0.14rem] border-white bg-neutral-800 text-white"
              />
            </FigureButton>
          </div>
        );
      })}
    </div>
  );
}

/** Leaves only the outline of a picture: the same one as `figure-outline`. */
function SpotFilter() {
  return (
    <svg aria-hidden className="absolute size-0">
      <filter id="figure-spot" x="-20%" y="-20%" width="140%" height="140%">
        <feMorphology in="SourceAlpha" operator="dilate" radius="4" result="all" />
        <feFlood floodColor="#fff" />
        <feComposite in2="all" operator="in" result="white" />
        <feMorphology in="SourceAlpha" operator="dilate" radius="1.5" result="dark" />
        <feMerge>
          <feMergeNode in="white" />
          <feMergeNode in="dark" />
        </feMerge>
        <feComposite in2="SourceAlpha" operator="out" />
      </filter>
    </svg>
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

/** The list that the figures are in. */
function Shelf({ sideways, children }: { sideways: boolean; children: ReactNode }) {
  // The padding leaves room for the outlines, which scrolling would cut off.
  const list = "-mx-1.5 grid gap-x-2 gap-y-3 p-1.5";
  if (!sideways) {
    return (
      <ul
        className={cn(
          list,
          "mt-3 grid-cols-[repeat(auto-fill,minmax(7rem,1fr))] content-start md:min-h-0 md:flex-1 md:overflow-y-auto md:[scrollbar-gutter:stable]",
        )}
      >
        {children}
      </ul>
    );
  }
  return (
    // The figures' size comes from how high this is.
    <div className="@container-size mt-3 min-h-0 flex-1">
      <ul
        className={cn(
          list,
          "figure-shelf h-full overflow-x-auto overflow-y-hidden overscroll-x-contain [scrollbar-width:none]",
        )}
      >
        {children}
      </ul>
    </div>
  );
}

/** Every figure in the folder, with a search box and a filter for the folders inside it. */
export function Figures({
  figures,
  pictures,
  placed,
  swapping,
  busy,
  manageable,
  sideways = false,
  searchBox,
  onChoose,
  onSwap,
  onTakeOff,
  onGrab,
  onExport,
  onRemove,
}: {
  figures: FigureFile[];
  pictures: FigurePictures;
  /** The slots of the figures on the portal, by ID. */
  placed: Map<string, number>;
  /** Whether the next figure that's chosen replaces one on the portal. */
  swapping: boolean;
  busy: boolean;
  manageable: boolean;
  /**
   * Whether the figures scroll sideways, in as many rows as fit. That's for a portal above
   * them on a touch screen: a finger that moves up drags a figure and doesn't scroll.
   */
  sideways?: boolean;
  searchBox: RefObject<HTMLInputElement | null>;
  onChoose: (id: string) => void;
  onSwap: (slot: number) => void;
  onTakeOff: (slot: number) => void;
  onGrab: Grab;
  onExport: (id: string) => void;
  onRemove: (figure: FigureFile) => void;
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
              className="aria-pressed:bg-foreground aria-pressed:text-background aria-pressed:hover:not-aria-disabled:bg-foreground/85"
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
        <Shelf sideways={sideways}>
          {found.map((figure) => {
            const { id, name, group, usable, character, model, base } = figure;
            const slot = placed.get(id);
            const isPlaced = slot !== undefined;
            const status = !usable ? "Not a figure file" : isPlaced ? "On the portal" : null;
            return (
              <li key={id} className="group/card relative">
                <FigureButton
                  name={name}
                  label={status ? `${name}: ${status}` : `${swapping ? "Swap in" : "Place"} ${name}`}
                  disabled={busy || !usable || (isPlaced && swapping)}
                  isPlaced={isPlaced}
                  searchBox={searchBox}
                  onChoose={() => onChoose(id)}
                  onSwap={() => isPlaced && onSwap(slot)}
                  onTakeOff={() => isPlaced && onTakeOff(slot)}
                  onGrab={(event, onStart) => {
                    if (isPlaced || character === null || model === null) return;
                    onGrab(event, { slot: null, id, name, character, model, base }, onStart);
                  }}
                  className={cn(
                    "group flex size-full flex-col items-center rounded-md p-2 text-center outline-none select-none hover:not-aria-disabled:bg-muted focus-visible:ring-3 focus-visible:ring-ring",
                    // Where the row is higher than a figure can be wide, it goes in the middle.
                    sideways ? "touch-pan-x justify-center" : "touch-pan-y",
                  )}
                >
                  <FigurePicture
                    name={name}
                    picture={usable ? pictures(figure) : undefined}
                    className={cn(
                      sideways ? "w-full" : "w-full max-w-28",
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
                </FigureButton>
                {manageable && !swapping && (
                  <Menu.Root>
                    <Menu.Trigger
                      render={
                        <ButtonPrimitive
                          aria-label={`More options for ${name}`}
                          className="absolute top-1 right-1 flex size-7 items-center justify-center rounded-md bg-background/85 text-muted-foreground opacity-0 outline-none backdrop-blur-xs transition-opacity group-focus-within/card:opacity-100 group-hover/card:opacity-100 hover:bg-muted hover:text-foreground focus-visible:opacity-100 focus-visible:ring-3 focus-visible:ring-ring data-[popup-open]:opacity-100 [@media(hover:none)]:opacity-100"
                        />
                      }
                    >
                      <MoreIcon />
                    </Menu.Trigger>
                    <Menu.Portal>
                      <Menu.Positioner align="end" sideOffset={4}>
                        <Menu.Popup className={MENU_POPUP_CLASS}>
                          <Menu.Item
                            className={MENU_ITEM_CLASS}
                            disabled={!usable}
                            onClick={() => onExport(id)}
                          >
                            Export .sky file
                          </Menu.Item>
                          <Menu.Item
                            className={cn(
                              MENU_ITEM_CLASS,
                              !isPlaced && "text-destructive data-[highlighted]:text-destructive",
                            )}
                            disabled={isPlaced}
                            onClick={() => onRemove(figure)}
                          >
                            {isPlaced ? "Take off portal to remove" : "Remove from collection"}
                          </Menu.Item>
                        </Menu.Popup>
                      </Menu.Positioner>
                    </Menu.Portal>
                  </Menu.Root>
                )}
              </li>
            );
          })}
        </Shelf>
      )}
    </>
  );
}

const MENU_POPUP_CLASS =
  "min-w-44 rounded-lg border bg-background p-1 text-sm shadow-lg outline-none";

const MENU_ITEM_CLASS =
  "flex cursor-default items-center rounded-md px-2.5 py-1.5 outline-none select-none data-[disabled]:opacity-50 data-[highlighted]:bg-muted";

function MoreIcon() {
  return (
    <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-current">
      <circle cx="3" cy="8" r="1.4" />
      <circle cx="8" cy="8" r="1.4" />
      <circle cx="13" cy="8" r="1.4" />
    </svg>
  );
}

/** Warns before permanently deleting a figure's `.sky` file and saved progress. */
function RemoveFigureDialog({
  figure,
  onClose,
  onExport,
  onConfirm,
}: {
  figure: FigureFile | null;
  onClose: () => void;
  onExport: (id: string) => Promise<string | null>;
  onConfirm: (figure: FigureFile) => Promise<void>;
}) {
  const [working, setWorking] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleOpenChange = (open: boolean) => {
    if (!open && !working) {
      setExported(null);
      setError(null);
      onClose();
    }
  };

  const backup = async () => {
    if (!figure) return;
    setWorking(true);
    setError(null);
    try {
      const saved = await onExport(figure.id);
      if (saved) setExported(saved);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setWorking(false);
    }
  };

  const remove = async () => {
    if (!figure) return;
    setWorking(true);
    setError(null);
    try {
      await onConfirm(figure);
      setExported(null);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setWorking(false);
    }
  };

  return (
    <AlertDialog.Root open={figure !== null} onOpenChange={handleOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className="fixed inset-0 bg-black/60" />
        <AlertDialog.Popup className="fixed top-1/2 left-1/2 w-[min(30rem,calc(100vw-2rem))] -translate-1/2 rounded-xl border bg-background p-5 outline-none">
          <AlertDialog.Title className="text-lg font-semibold wrap-anywhere">
            Remove {figure?.name}?
          </AlertDialog.Title>
          <AlertDialog.Description className="mt-1.5 text-sm leading-relaxed text-pretty text-muted-foreground">
            This permanently deletes {figure?.name}&apos;s .sky file from your collection.
            All saved progress — level, stats, gold, upgrades, hats, and nickname — will be
            lost and can&apos;t be undone.
          </AlertDialog.Description>
          {exported && (
            <p role="status" className="mt-3 text-sm text-muted-foreground">
              Saved a backup copy as {exported}.
            </p>
          )}
          {error && (
            <p role="alert" className="mt-3 text-sm text-destructive">
              {error}
            </p>
          )}
          <div className="mt-5 flex flex-wrap items-center justify-end gap-2">
            {figure?.usable && (
              <Button
                variant="ghost"
                size="sm"
                disabled={working}
                onClick={() => void backup()}
                className="mr-auto"
              >
                Export backup first
              </Button>
            )}
            <AlertDialog.Close
              render={<Button variant="secondary" size="sm" disabled={working} />}
            >
              Cancel
            </AlertDialog.Close>
            <Button
              variant="destructive"
              size="sm"
              disabled={working}
              onClick={() => void remove()}
            >
              Remove permanently
            </Button>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}

function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="mt-4 leading-relaxed text-destructive">
      {children}
    </p>
  );
}

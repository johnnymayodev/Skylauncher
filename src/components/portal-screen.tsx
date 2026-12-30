import { useRef, useState, type ReactNode } from "react";
import { Portal } from "@/components/portal";
import { Button } from "@/components/ui/button";
import { useDolphinOpen, type Dolphin } from "@/lib/dolphin";
import {
  useFigureLibrary,
  type FigureFile,
  type PortalGames,
  type PortalState,
  type SkylauncherPortal,
} from "@/lib/portal";

const either = new Intl.ListFormat("en", { type: "disjunction" });

/** Where figures are placed on, swapped on and removed from the portal. */
export function PortalScreen({
  portal,
  dolphin,
  games,
  onChooseGames,
  locked,
}: {
  portal: SkylauncherPortal;
  dolphin: Dolphin;
  games: PortalGames;
  onChooseGames: () => void;
  /** Whether Windows asks for permission each time the portal is plugged in. */
  locked: boolean;
}) {
  const { state, busy, error } = portal;
  const figures = useFigureLibrary();
  const [swappingSlot, setSwappingSlot] = useState<number | null>(null);
  const [search, setSearch] = useState("");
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
    <div className="grid items-start gap-x-16 gap-y-12 md:grid-cols-[minmax(0,22rem)_minmax(0,1fr)]">
      <section aria-labelledby="portal-heading" className="md:sticky md:top-6">
        <Portal
          lit={state.connection === "connected"}
          color={state.light}
          className="w-full max-md:mx-auto max-md:max-w-56"
        />
        <h1
          id="portal-heading"
          ref={heading}
          tabIndex={-1}
          className="mt-6 font-display text-3xl font-semibold tracking-tight outline-none"
        >
          Skylauncher portal
        </h1>
        <Connection portal={portal} state={state} locked={locked}>
          <NoGame dolphin={dolphin} games={games} onChooseGames={onChooseGames} />
        </Connection>

        {state.figures.length > 0 ? (
          <ul aria-label="On the portal" className="mt-6 divide-y border-y">
            {state.figures.map(({ slot, name }) => (
              <li key={slot} className="flex items-center gap-1 py-2">
                <span className="mr-auto min-w-0 font-medium wrap-anywhere">{name}</span>
                <Button
                  variant="ghost"
                  aria-label={`Swap ${name}`}
                  aria-pressed={slot === swappingSlot}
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
                  className="-mr-4"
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
          <p className="mt-6 text-muted-foreground">No figures on the portal.</p>
        )}
        {(error ?? state.saveError) && <Alert>{error ?? state.saveError}</Alert>}
        {state.connection === "connected" && (
          <Button variant="outline" className="mt-6" onClick={portal.unplug} disabled={busy}>
            Unplug
          </Button>
        )}
      </section>

      <section aria-labelledby="figures-heading">
        <div className="flex min-h-10 flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <h2 id="figures-heading" className="font-display text-2xl font-semibold tracking-tight">
            {swapping ? `Swap ${swapping.name} for…` : "Your figures"}
          </h2>
          {swapping ? (
            <Button variant="outline" onClick={() => setSwappingSlot(null)}>
              Cancel
            </Button>
          ) : (
            figures.library?.state === "ready" && (
              <Button variant="ghost" className="-mr-4" onClick={figures.chooseFolder}>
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
            <>
              <input
                ref={searchBox}
                type="search"
                aria-label="Search your figures"
                placeholder="Search"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                className="mt-4 h-10 w-full rounded-lg border bg-transparent px-3 text-sm outline-none placeholder:text-muted-foreground focus-visible:ring-3 focus-visible:ring-ring"
              />
              <FigureList
                figures={figures.library.figures}
                search={search}
                placed={placed}
                action={swapping ? "Swap in" : "Place"}
                busy={busy}
                onChoose={choose}
              />
            </>
          ))}
      </section>
    </div>
  );
}

function Connection({
  portal,
  state,
  locked,
  children,
}: {
  portal: SkylauncherPortal;
  state: PortalState;
  locked: boolean;
  /** Shown while it's plugged in and no game is using it. */
  children: ReactNode;
}) {
  if (state.connection === "connected") {
    return state.inGame ? (
      <p role="status" className="mt-2 leading-relaxed text-muted-foreground">
        A game is using the portal.
      </p>
    ) : (
      children
    );
  }
  const connecting = state.connection === "connecting";
  return (
    <>
      <p role="status" className="mt-2 leading-relaxed text-muted-foreground">
        {!connecting
          ? "Not plugged in, so games can't see it."
          : locked
            ? "Choose Yes when Windows asks for permission."
            : "Plugging in…"}
      </p>
      {state.problem && <Alert>{state.problem}</Alert>}
      <Button className="mt-4" onClick={portal.plugIn} disabled={connecting || portal.busy}>
        Plug in
      </Button>
      {locked && (
        <p className="mt-4 leading-relaxed text-muted-foreground">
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
  games,
  onChooseGames,
}: {
  dolphin: Dolphin;
  games: PortalGames;
  onChooseGames: () => void;
}) {
  const isOpen = useDolphinOpen();
  const opening = dolphin.pending === "open";
  if (!games.list) {
    return (
      <>
        <p role="status" className="mt-2 leading-relaxed text-muted-foreground">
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
        <p role="status" className="mt-2 leading-relaxed text-muted-foreground">
          Plugged in, but none of your games use it yet.
        </p>
        <Button className="mt-4" onClick={onChooseGames}>
          Choose games
        </Button>
      </>
    );
  }
  return (
    <>
      <p role="status" className="mt-2 leading-relaxed text-muted-foreground">
        Plugged in. Start {either.format(names)} in Dolphin.
      </p>
      {isOpen && (
        <p className="mt-2 leading-relaxed text-muted-foreground">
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
        <Button variant="outline" onClick={onChooseGames}>
          Choose games
        </Button>
      </div>
    </>
  );
}

function FigureList({
  figures,
  search,
  placed,
  action,
  busy,
  onChoose,
}: {
  figures: FigureFile[];
  search: string;
  placed: Set<string>;
  action: "Place" | "Swap in";
  busy: boolean;
  onChoose: (id: string) => void;
}) {
  const wanted = search.trim().toLowerCase();
  const found = figures.filter(({ name, group }) =>
    `${name} ${group ?? ""}`.toLowerCase().includes(wanted),
  );
  if (found.length === 0) {
    return <p className="mt-4 text-muted-foreground">No figures match "{search.trim()}".</p>;
  }
  return (
    <ul className="mt-2 divide-y">
      {found.map(({ id, name, group, usable }) => {
        const label = !usable
          ? "Not a figure file"
          : placed.has(id)
            ? "On the portal"
            : action;
        return (
          <li key={id} className="flex items-center gap-4 py-2">
            <div className="mr-auto min-w-0 wrap-anywhere">
              <p>{name}</p>
              {group && <p className="text-sm text-muted-foreground">{group}</p>}
            </div>
            <Button
              variant={label === action ? "outline" : "ghost"}
              aria-label={label === action ? `${action} ${name}` : `${name}: ${label}`}
              // What a figure's row says must stay readable, unlike a button that's off.
              className={label === action ? undefined : "aria-disabled:opacity-100"}
              disabled={busy || label !== action}
              onClick={() => onChoose(id)}
            >
              {label}
            </Button>
          </li>
        );
      })}
    </ul>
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

import type { ReactNode } from "react";
import { GamePortal } from "@/components/game-portal";
import { Button } from "@/components/ui/button";
import type { Dolphin } from "@/lib/dolphin";
import { useGameLibrary } from "@/lib/library";
import { cn } from "@/lib/utils";

/** Every Skylanders game for Wii, with the ones that Dolphin has in color. */
export function LibraryScreen({ dolphin }: { dolphin: Dolphin }) {
  const { library, error, dolphinOpen } = useGameLibrary();

  if (!library) {
    return error && <Alert>{error}</Alert>;
  }

  const { games, folders, unavailable } = library;

  return (
    <section aria-labelledby="library-heading">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <h1
          id="library-heading"
          className="font-display text-4xl font-semibold tracking-tight"
        >
          Skylanders games
        </h1>
        <Button onClick={dolphin.open} disabled={dolphin.pending !== null}>
          {dolphin.pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
        </Button>
      </div>
      {error && <Alert>{error}</Alert>}
      {dolphin.error && <Alert>{dolphin.error}</Alert>}
      <ul className="mt-6 flex flex-wrap justify-center gap-x-12 gap-y-6">
        {games.map(({ id, name, found }) => (
          <li key={id} className="w-56 text-center">
            <GamePortal id={id} found={found} className="w-full" />
            <p
              className={cn(
                "mt-2 font-display text-lg font-semibold",
                !found && "text-muted-foreground",
              )}
            >
              {name}
            </p>
            <p className={cn("text-sm text-muted-foreground", found && "sr-only")}>
              {found ? "In Dolphin" : "Not found"}
            </p>
          </li>
        ))}
      </ul>
      {games.some((game) => !game.found) && (
        <div className="mt-8 space-y-2 text-sm leading-relaxed text-muted-foreground">
          {folders.length === 0 ? (
            <p>
              To add your games, open Dolphin, double-click its empty game list, and choose
              the folder with your games.
            </p>
          ) : (
            <>
              <p>The gray games aren't in Dolphin's game folders:</p>
              <ul>
                {folders.map((folder) => (
                  <li key={folder}>
                    <span className="text-foreground wrap-anywhere select-text">
                      {folder}
                    </span>
                    {unavailable.includes(folder) && " (can't be opened)"}
                  </li>
                ))}
              </ul>
            </>
          )}
          {/* Only while it's open, when a folder that was just added can still be missing. */}
          {dolphinOpen && (
            <p>
              Just added a folder in Dolphin? Its games light up here once you close Dolphin.
            </p>
          )}
        </div>
      )}
    </section>
  );
}

function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="mt-4 leading-relaxed text-destructive">
      {children}
    </p>
  );
}

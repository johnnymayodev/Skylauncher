import { useState } from "react";
import { DolphinSetup } from "@/components/dolphin-setup";
import { Portal } from "@/components/portal";
import { PortalGamesSettings } from "@/components/portal-games";
import { PortalScreen } from "@/components/portal-screen";
import { PortalSetup } from "@/components/portal-setup";
import { Button } from "@/components/ui/button";
import { useDolphin, type Dolphin } from "@/lib/dolphin";
import { useDriver, usePortalGames, useSkylauncherPortal } from "@/lib/portal";

type View = "library" | "portal" | "settings";

export function App() {
  const dolphin = useDolphin();
  const driver = useDriver();
  const portal = useSkylauncherPortal();
  // Hidden until it's known, so that it never shows up only to go away.
  const portalSupported =
    driver.error !== null ||
    (driver.status !== null && driver.status.state !== "unsupported");
  const games = usePortalGames(
    portalSupported && dolphin.status?.state === "ready" ? dolphin.status.path : null,
  );
  const [view, setView] = useState<View>("library");
  /** Whether Settings was opened to choose games, so it starts there. */
  const [choosingGames, setChoosingGames] = useState(false);

  // Nothing else works without Dolphin, so setup takes over until it's ready.
  if (dolphin.status?.state !== "ready") {
    return (
      <main className="mx-auto grid min-h-screen max-w-5xl items-center px-8 py-12">
        <DolphinSetup dolphin={dolphin} heading="h1" />
      </main>
    );
  }

  const portalReady =
    driver.status?.state === "ready" || driver.status?.state === "locked";
  // Without the driver there's nothing to turn on, but there may be games to turn off.
  const showGames = portalReady || games.list?.some((game) => game.usesPortal);

  return (
    <div className="mx-auto flex min-h-screen max-w-5xl flex-col px-8">
      <header className="flex items-center justify-between py-5">
        <p className="font-display text-lg font-semibold">Skylauncher</p>
        <nav className="-mr-4 flex">
          <NavButton current={view === "library"} onClick={() => setView("library")}>
            Library
          </NavButton>
          {portalSupported && (
            <NavButton current={view === "portal"} onClick={() => setView("portal")}>
              Portal
            </NavButton>
          )}
          <NavButton
            current={view === "settings"}
            onClick={() => {
              setChoosingGames(false);
              setView("settings");
            }}
          >
            Settings
          </NavButton>
        </nav>
      </header>
      <main className="flex flex-1 flex-col pt-6 pb-12">
        {view === "library" && <Library dolphin={dolphin} />}
        {view === "portal" &&
          (portalReady ? (
            <PortalScreen
              portal={portal}
              dolphin={dolphin}
              games={games}
              onChooseGames={() => {
                setChoosingGames(true);
                setView("settings");
              }}
              locked={driver.status?.state === "locked"}
            />
          ) : (
            <div className="my-auto">
              <PortalSetup driver={driver} heading="h1" />
            </div>
          ))}
        {view === "settings" && (
          <>
            <h1 className="sr-only">Settings</h1>
            <DolphinSetup dolphin={dolphin} heading="h2" />
            {portalSupported && showGames && (
              <div className="mt-16 border-t pt-16">
                <PortalGamesSettings games={games} goTo={choosingGames} />
              </div>
            )}
            {portalSupported && (
              <div className="mt-16 border-t pt-16">
                <PortalSetup driver={driver} heading="h2" />
              </div>
            )}
          </>
        )}
      </main>
    </div>
  );
}

function NavButton({
  current,
  ...props
}: {
  current: boolean;
  onClick: () => void;
  children: string;
}) {
  return (
    <Button variant="ghost" aria-current={current ? "page" : undefined} {...props} />
  );
}

function Library({ dolphin }: { dolphin: Dolphin }) {
  const { pending, error } = dolphin;
  return (
    <div className="m-auto flex max-w-md flex-col items-center text-center">
      <Portal lit className="w-64" />
      <h1 className="mt-8 font-display text-3xl font-semibold tracking-tight">
        No games here yet
      </h1>
      <p className="mt-3 leading-relaxed text-muted-foreground">
        Skylauncher can't list your games yet. Until it can, open Dolphin and
        start them from there.
      </p>
      <Button className="mt-6" onClick={dolphin.open} disabled={pending !== null}>
        {pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
      </Button>
      {error && (
        <p role="alert" className="mt-5 leading-relaxed text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}

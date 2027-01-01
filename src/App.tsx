import { useState } from "react";
import { DolphinSetup } from "@/components/dolphin-setup";
import { LibraryScreen } from "@/components/library-screen";
import { PortalScreen } from "@/components/portal-screen";
import { PortalSetup } from "@/components/portal-setup";
import { SettingsScreen } from "@/components/settings-screen";
import { Sidebar, type View } from "@/components/sidebar";
import { useDolphin, useLastGame, useRunningDolphin } from "@/lib/dolphin";
import { useGameCovers } from "@/lib/library";
import {
  useDriver,
  useFigureModels,
  useFigurePictures,
  usePlayPortal,
  usePortalGames,
  useSkylauncherPortal,
} from "@/lib/portal";

export function App() {
  const dolphin = useDolphin();
  const running = useRunningDolphin();
  const [lastGame, rememberGame] = useLastGame(running);
  const driver = useDriver();
  const portal = useSkylauncherPortal();
  const playPortal = usePlayPortal();
  // Hidden until it's known, so that it never shows up only to go away.
  const portalSupported =
    driver.error !== null ||
    (driver.status !== null && driver.status.state !== "unsupported");
  const portalDolphin =
    portalSupported && dolphin.status?.state === "ready" ? dolphin.status.path : null;
  const games = usePortalGames(portalDolphin, running?.game ?? null);
  const models = useFigureModels();
  const pictures = useFigurePictures(models, portalDolphin);
  const covers = useGameCovers();
  const [selectedGame, setSelectedGame] = useState<string | null>(null);
  const [view, setView] = useState<View>("library");
  /** Whether Settings was opened to choose games, so it starts there. */
  const [choosingGames, setChoosingGames] = useState(false);

  // Nothing else works without Dolphin, so setup takes over until it's ready.
  if (dolphin.status?.state !== "ready") {
    return (
      <main className="mx-auto grid min-h-screen max-w-160 items-center px-8 py-12">
        <DolphinSetup dolphin={dolphin} />
      </main>
    );
  }

  const portalReady =
    driver.status?.state === "ready" || driver.status?.state === "locked";
  // Without the driver there's nothing to turn on, but there may be games to turn off.
  const showGames = portalReady || games.list?.some((game) => game.usesPortal);

  return (
    <div className="grid h-dvh grid-rows-[auto_minmax(0,1fr)] md:grid-cols-[13rem_minmax(0,1fr)] md:grid-rows-1">
      <Sidebar
        views={portalSupported ? ["library", "portal", "settings"] : ["library", "settings"]}
        current={view}
        portal={portalReady ? portal.state : null}
        onGo={(view) => {
          setChoosingGames(false);
          setView(view);
        }}
      />
      <main className="min-w-0 overflow-y-auto px-5 py-6 md:px-10 md:pb-8">
        {view === "library" && (
          <LibraryScreen
            dolphin={dolphin}
            dolphinOpen={running?.open === true}
            runningGame={running?.game ?? null}
            lastGame={lastGame}
            covers={covers}
            // Nothing to warn about if the user doesn't want the portal with their games.
            missingPortal={
              portalSupported && !portalReady && playPortal.on === true ? driver : null
            }
            onSetUpPortal={() => setView("portal")}
            selected={selectedGame}
            onSelect={setSelectedGame}
            onPlayed={(id, result) => {
              if (result.portalGames) games.sync(result.portalGames);
              rememberGame(id);
              if (result.portalReady) {
                setChoosingGames(false);
                setView("portal");
              }
            }}
          />
        )}
        {view === "portal" &&
          (portalReady ? (
            <PortalScreen
              portal={portal}
              pictures={pictures}
              dolphin={dolphin}
              running={running}
              playing={lastGame ?? games.list?.find((game) => game.usesPortal)?.id ?? null}
              games={games}
              onChooseGames={() => {
                setChoosingGames(true);
                setView("settings");
              }}
              locked={driver.status?.state === "locked"}
            />
          ) : (
            <div className="mx-auto max-w-5xl">
              <PortalSetup driver={driver} />
            </div>
          ))}
        {view === "settings" && (
          <SettingsScreen
            dolphin={dolphin}
            dolphinPath={dolphin.status.path}
            games={portalSupported && showGames ? games : null}
            goToGames={choosingGames}
            models={models}
            driver={portalSupported ? driver : null}
            playPortal={playPortal}
            onSetUpPortal={() => setView("portal")}
          />
        )}
      </main>
    </div>
  );
}

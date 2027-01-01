import { Progress } from "@base-ui/react/progress";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { driverSteps } from "@/components/portal-setup";
import { RemoveDriver } from "@/components/remove-driver";
import { SettingsRow, SettingsSection } from "@/components/settings-layout";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import type { Dolphin } from "@/lib/dolphin";
import {
  useFigureLibrary,
  type Driver,
  type FigureModels,
  type PlayPortal,
  type PortalGames,
} from "@/lib/portal";

export function SettingsScreen({
  dolphin,
  dolphinPath,
  games,
  goToGames,
  models,
  driver,
  playPortal,
  onSetUpPortal,
}: {
  dolphin: Dolphin;
  dolphinPath: string;
  /** `null` if there's no portal for them to use. */
  games: PortalGames | null;
  /** Whether to start at the games. */
  goToGames: boolean;
  models: FigureModels;
  /** `null` on computers that can't have the portal. */
  driver: Driver | null;
  playPortal: PlayPortal;
  onSetUpPortal: () => void;
}) {
  return (
    <div className="mx-auto max-w-4xl">
      <h1 className="px-4 text-3xl font-semibold tracking-tight">Settings</h1>
      <div className="mt-6 space-y-8">
        <SettingsSection title="Dolphin">
          <SettingsRow
            title="Dolphin app"
            description="Your installation of Dolphin."
            status={dolphinPath}
            error={dolphin.error}
            control={
              <>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={dolphin.open}
                  disabled={dolphin.pending !== null}
                >
                  {dolphin.pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={dolphin.choose}
                  disabled={dolphin.pending !== null}
                >
                  Change
                </Button>
              </>
            }
          />
        </SettingsSection>
        {games && <Games games={games} goTo={goToGames} />}
        {driver && (
          <>
            <SettingsSection title="Figures">
              <FiguresFolder />
              <FigurePictures models={models} />
            </SettingsSection>
            <SettingsSection title="Portal">
              <SettingsRow
                toggle
                title="Plug in the portal when you press Play"
                description="Also makes the game use it. When this is off, Play only starts the game and leaves the portal as it is."
                error={playPortal.error}
                control={
                  playPortal.on !== null && (
                    <Switch
                      checked={playPortal.on}
                      readOnly={playPortal.busy}
                      onCheckedChange={(checked) => void playPortal.set(checked)}
                    />
                  )
                }
              />
              <PortalDriver driver={driver} onSetUp={onSetUpPortal} />
            </SettingsSection>
          </>
        )}
      </div>
    </div>
  );
}

/** Where the user adds the portal to their games, and removes it. */
function Games({ games, goTo }: { games: PortalGames; goTo: boolean }) {
  const { list, busy, error } = games;
  const heading = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    if (!goTo) return;
    heading.current?.scrollIntoView();
    heading.current?.focus({ preventScroll: true });
  }, [goTo]);

  return (
    <SettingsSection
      headingRef={heading}
      title="Games that use the portal"
      description="Each game can use the Skylauncher portal or Dolphin's own."
      error={error}
    >
      {list?.map((game) => (
        <SettingsRow
          key={game.id}
          toggle
          title={game.name}
          status={
            games.needsRestart(game) && (
              <span className="text-warning">
                Restart the game for this change to take effect.
              </span>
            )
          }
          control={
            <Switch
              checked={game.usesPortal}
              // Keeps keyboard focus in place, unlike turning it off while saving.
              readOnly={busy}
              onCheckedChange={(checked) => void games.set(game.id, checked)}
            />
          }
        />
      ))}
    </SettingsSection>
  );
}

function FiguresFolder() {
  const { library, busy, error, chooseFolder, resetFolder, exportAllFigures } = useFigureLibrary();
  const [exporting, setExporting] = useState(false);
  const [exportNotice, setExportNotice] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);

  const exportAll = async () => {
    setExporting(true);
    setExportNotice(null);
    setExportError(null);
    try {
      const result = await exportAllFigures();
      if (result) {
        setExportNotice(
          `Exported ${result.exported} ${result.exported === 1 ? "figure" : "figures"}.`,
        );
      }
    } catch (cause) {
      setExportError(String(cause));
    } finally {
      setExporting(false);
    }
  };

  let status: ReactNode = null;
  if (library?.state === "ready") {
    status = (
      <>
        <p>{library.folder}</p>
        {exportNotice && <p className="text-muted-foreground">{exportNotice}</p>}
      </>
    );
  }
  if (library?.state === "unavailable") {
    status = (
      <span className="text-destructive">
        {library.folder} can't be opened. Reconnect its drive, or choose another folder.
      </span>
    );
  }
  const hasUsable =
    library?.state === "ready" && library.figures.some((figure) => figure.usable);
  const canReset =
    library?.state === "unavailable" || (library?.state === "ready" && !library.isDefault);

  return (
    <SettingsRow
      title="Figures folder"
      description="Where your .sky files are. Games save progress to them, so keep a backup."
      status={status}
      error={error ?? exportError}
      control={
        <>
          {canReset && (
            <Button
              size="sm"
              variant="ghost"
              onClick={resetFolder}
              disabled={busy || exporting}
            >
              Use default
            </Button>
          )}
          {hasUsable && (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => void exportAll()}
              disabled={busy || exporting}
            >
              Export all
            </Button>
          )}
          <Button
            size="sm"
            variant="secondary"
            onClick={chooseFolder}
            disabled={busy || exporting}
          >
            Change
          </Button>
        </>
      }
    />
  );
}

/** Where the user makes pictures and 3D models of the figures from their own copy of the game. */
function FigurePictures({ models }: { models: FigureModels }) {
  const { status, error } = models;
  const making = status?.making ?? null;
  const made = status !== null && status.pictures.length > 0;
  const hasGame = status?.games.some(({ found }) => found) ?? false;
  const hasNewGame = status?.games.some(({ found, used }) => found && !used) ?? false;
  const busy = models.busy || making !== null;

  let state: string | null = null;
  if (status && !making) {
    if (made) {
      state = `${status.pictures.length} pictures are ready.`;
      if (status.outdated) {
        state = "Make them again to get the 3D models that this version of Skylauncher can show.";
      } else if (hasNewGame) {
        state += " Make them again to add the ones from your other game.";
      }
    }
    if (!hasGame) {
      const missing =
        "Neither game is in Dolphin's game folders. Add the folder with your games in Dolphin first.";
      state = made && !status.outdated ? state : missing;
    }
  }

  return (
    <SettingsRow
      title="Figure pictures and 3D models"
      description="Made from your own games: figures from Spyro's Adventure, and traps from Trap Team."
      status={state}
      error={error}
      control={
        status &&
        (hasGame || made) && (
          <>
            {hasGame && (
              <Button
                size="sm"
                variant={made && !status.outdated ? "secondary" : "default"}
                onClick={models.make}
                disabled={busy}
              >
                {made ? "Make them again" : "Make pictures"}
              </Button>
            )}
            {made && (
              <Button size="sm" variant="secondary" onClick={models.remove} disabled={busy}>
                Remove pictures
              </Button>
            )}
          </>
        )
      }
    >
      {making && (
        <Progress.Root
          value={making.total > 0 ? making.done : null}
          max={making.total || 1}
          getAriaValueText={() => progressText(making)}
          className="mt-3"
        >
          <Progress.Label className="text-sm">{progressText(making)}</Progress.Label>
          <Progress.Track className="mt-2 h-1.5 overflow-hidden rounded-full bg-muted">
            <Progress.Indicator className="h-full bg-primary" />
          </Progress.Track>
        </Progress.Root>
      )}
    </SettingsRow>
  );
}

function progressText({ done, total }: { done: number; total: number }) {
  return total > 0 ? `Making pictures: ${done} of ${total}` : "Reading the game";
}

/** The portal's driver once it's there. The Portal screen explains it and installs it. */
function PortalDriver({ driver, onSetUp }: { driver: Driver; onSetUp: () => void }) {
  const { status, busy, error } = driver;
  const [checkedAt, setCheckedAt] = useState<string | null>(null);

  const checkAgain = (
    <Button
      size="sm"
      variant="secondary"
      onClick={async () => {
        await driver.check();
        setCheckedAt(new Date().toLocaleTimeString());
      }}
      disabled={busy}
    >
      Check again
    </Button>
  );
  const remove = <RemoveDriver driver={driver} size="sm" />;

  let state: ReactNode = null;
  let control: ReactNode = null;
  const notOurs = status !== null && "removable" in status && !status.removable;

  switch (status?.state) {
    case undefined:
      control = error && checkAgain;
      break;
    case "notInstalled":
      state = "Not installed.";
      control = (
        <Button size="sm" onClick={onSetUp}>
          Set up
        </Button>
      );
      break;
    case "changing":
      state = driverSteps[status.change][status.step];
      break;
    case "restartNeeded":
      state =
        status.change === "install"
          ? "Installed. The portal will be ready after your PC restarts. Save your work first."
          : "Removed. Windows clears away the last of it when your PC restarts. Save your work first.";
      control = (
        <Button size="sm" onClick={driver.restart} disabled={busy}>
          Restart now
        </Button>
      );
      break;
    case "ready":
      state = `usbip-win2 ${status.version} is installed.`;
      control = status.removable && remove;
      break;
    case "locked":
      state = `usbip-win2 ${status.version} is installed. Another program on this PC has locked it, so Windows asks for permission each time you plug in the portal. Skylauncher leaves the driver and its lock as they are.`;
      break;
    case "notResponding":
      state = (
        <>
          <p className="text-destructive">
            It isn't responding. Restart your PC, then check again.
            {status.removable && " If that doesn't help, remove it and set it up again."}
          </p>
          <p>{status.reason}</p>
          {/* Without this, a check that comes to the same result looks like nothing happened. */}
          {checkedAt && <p>Checked again at {checkedAt}. It still isn't responding.</p>}
        </>
      );
      control = (
        <>
          {checkAgain}
          {status.removable && remove}
        </>
      );
      break;
  }

  return (
    <SettingsRow
      title="USB driver"
      description={
        notOurs
          ? "Lets games see the portal. Installed by another program, so you can only remove it in Windows Settings."
          : "Lets games see the portal."
      }
      status={state}
      error={error}
      control={control}
    />
  );
}

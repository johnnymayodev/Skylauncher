import { Progress } from "@base-ui/react/progress";
import { Button } from "@/components/ui/button";
import type { FigureModels } from "@/lib/portal";

/** Where the user makes pictures and 3D models of the figures from their own copy of the game. */
export function FigureModelsSettings({ models }: { models: FigureModels }) {
  const { status, busy, error } = models;
  const making = status?.making ?? null;
  const made = status !== null && status.pictures.length > 0;
  const hasGame = status?.games.some(({ found }) => found) ?? false;

  return (
    <section aria-labelledby="figure-models-heading" className="max-w-xl">
      <h2
        id="figure-models-heading"
        className="text-4xl font-semibold tracking-tight text-balance"
      >
        Figure pictures
      </h2>
      <div className="mt-4 space-y-3 leading-relaxed text-muted-foreground">
        <p>
          Skylauncher can make pictures and 3D models of the figures from your copy of
          Spyro's Adventure, so that they stand on the portal. Figures that aren't in that
          game keep their initials.
        </p>
        <p>
          They stay on this PC. Making them needs about 1 GB of free space for a
          moment.
        </p>
      </div>
      {error && (
        <p role="alert" className="mt-5 leading-relaxed text-destructive">
          {error}
        </p>
      )}
      {status && !hasGame && (
        <p className="mt-5 leading-relaxed">
          Spyro's Adventure isn't in Dolphin's game folders. Add its folder in Dolphin first.
        </p>
      )}
      {making ? (
        <Progress.Root
          value={making.total > 0 ? making.done : null}
          max={making.total || 1}
          getAriaValueText={() => progressText(making)}
          className="mt-6"
        >
          <Progress.Label className="font-medium">{progressText(making)}</Progress.Label>
          <Progress.Track className="mt-3 h-1.5 overflow-hidden rounded-full bg-muted">
            <Progress.Indicator className="h-full bg-primary" />
          </Progress.Track>
        </Progress.Root>
      ) : (
        made && (
          <p role="status" className="mt-5 leading-relaxed">
            {status.outdated
              ? "Make them again to get the 3D models that this version of Skylauncher can show."
              : `${status.pictures.length} figures are ready.`}
          </p>
        )
      )}
      {status && (hasGame || made) && (
        <div className="mt-6 flex flex-wrap gap-3">
          {hasGame && (
            <Button
              variant={made && !status.outdated ? "secondary" : "default"}
              onClick={models.make}
              disabled={busy || making !== null}
            >
              {made ? "Make them again" : "Make pictures"}
            </Button>
          )}
          {made && (
            <Button
              variant="secondary"
              onClick={models.remove}
              disabled={busy || making !== null}
            >
              Remove pictures
            </Button>
          )}
        </div>
      )}
    </section>
  );
}

function progressText({ done, total }: { done: number; total: number }) {
  return total > 0 ? `Making pictures: ${done} of ${total}` : "Reading the game";
}

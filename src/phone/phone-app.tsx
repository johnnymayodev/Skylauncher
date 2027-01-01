import { useCallback, useRef, useState } from "react";
import { Dragged, preview, useFigureDrag, type Bounded } from "@/components/figure-drag";
import { isOriginal, Portal } from "@/components/portal";
import { Portal3D } from "@/components/portal-3d";
import { Figures, Standing } from "@/components/portal-screen";
import { Button } from "@/components/ui/button";
import type { PortalState } from "@/lib/portal";
import {
  usePhoneFigures,
  usePhonePictures,
  usePhonePortal,
  useRunningGame,
} from "@/phone/remote";

/**
 * The Portal screen for a phone's browser: the same portal and figures as in the app, which
 * is where figures are added and the portal is plugged in.
 */
export function PhoneApp() {
  const portal = usePhonePortal();
  const { state, trouble, busy, error } = portal;
  const pictures = usePhonePictures();
  const placedFigures = state?.figures ?? [];
  const figures = usePhoneFigures(placedFigures.map(({ id }) => id));
  const game = useRunningGame(state?.inGame);
  const [swappingSlot, setSwappingSlot] = useState<number | null>(null);
  const [only2D, setOnly2D] = useState(false);
  const use2D = useCallback(() => setOnly2D(true), []);
  const searchBox = useRef<HTMLInputElement>(null);
  const portalBox = useRef<Bounded>(null);

  // Looked up each time, so removing the figure also ends the swap.
  const swapping = placedFigures.find(({ slot }) => slot === swappingSlot);
  const choose = async (id: string) => {
    if (!swapping) return portal.place(id);
    const worked = await portal.swap(swapping.slot, id);
    if (worked) setSwappingSlot(null);
    return worked;
  };
  const { drag, picture, grab } = useFigureDrag({
    portal: portalBox,
    placed: placedFigures,
    onDrop: ({ id, slot }) => (slot === null ? choose(id) : portal.remove(slot)),
  });

  const shown = preview(placedFigures, drag, swapping?.slot);
  const locksFigures = busy || swapping !== undefined || drag !== null;
  const lit = state?.connection === "connected";
  // The portal that came with the game that's running, as far as the PC can tell.
  const playing = game?.id ?? null;

  return (
    <div className="mx-auto flex h-dvh max-w-3xl flex-col px-[max(1rem,env(safe-area-inset-left))] pt-[max(1rem,env(safe-area-inset-top))]">
      <h1 className="text-2xl font-semibold tracking-tight">Portal</h1>
      <p role="status" className="mt-0.5 leading-relaxed text-muted-foreground">
        {trouble ?? describe(state, game?.name)}
      </p>
      {(error ?? state?.saveError) && (
        <p role="alert" className="mt-2 leading-relaxed text-destructive">
          {error ?? state?.saveError}
        </p>
      )}

      {state && (
        // As big as fits, whichever of the width and the height runs out first.
        <div className="@container-size my-2 grid h-[min(19rem,40dvh)] shrink-0 place-items-center">
          {isOriginal(playing) && !only2D ? (
            <Portal3D
              ref={portalBox}
              lit={lit}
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
              lit={lit}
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
                onTakeOff={(slot) => void portal.remove(slot)}
                onGrab={grab}
              />
            </Portal>
          )}
        </div>
      )}

      {figures && (
        <section
          aria-labelledby="figures-heading"
          className="-mx-1.5 flex min-h-0 flex-1 flex-col overflow-y-auto border-t px-1.5 pt-3 pb-[max(1.5rem,env(safe-area-inset-bottom))]"
        >
          <div className="flex min-h-10 items-center justify-between gap-4">
            <h2 id="figures-heading" className="text-lg font-semibold wrap-anywhere">
              {swapping ? `Swap ${swapping.name} for…` : "Your figures"}
            </h2>
            {swapping && (
              <Button variant="secondary" onClick={() => setSwappingSlot(null)}>
                Cancel
              </Button>
            )}
          </div>
          {figures.length === 0 ? (
            <p className="mt-3 leading-relaxed text-muted-foreground">
              No figures yet. Add some in Skylauncher on your PC.
            </p>
          ) : (
            <Figures
              figures={figures}
              pictures={pictures}
              placed={new Map(placedFigures.map(({ id, slot }) => [id, slot]))}
              swapping={swapping !== undefined}
              busy={busy || drag !== null}
              // Files are looked after on the PC.
              manageable={false}
              searchBox={searchBox}
              onChoose={choose}
              onSwap={setSwappingSlot}
              onTakeOff={(slot) => void portal.remove(slot)}
              onGrab={grab}
              onExport={() => {}}
              onRemove={() => {}}
            />
          )}
        </section>
      )}

      {drag && !drag.isDropped && <Dragged drag={drag} ref={picture} pictures={pictures} />}
    </div>
  );
}

/** What the portal is doing, as the Portal screen says it. */
function describe(state: PortalState | null, game: string | undefined) {
  if (!state) return "Connecting to Skylauncher…";
  if (state.connection !== "connected") {
    return "Not plugged in, so games can't see it. Plug it in from Skylauncher on your PC.";
  }
  return state.inGame
    ? `${game ?? "A game"} is using the portal.`
    : "Plugged in. No game is using it yet.";
}

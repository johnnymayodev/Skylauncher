import { useEffect, useRef } from "react";
import { Switch } from "@/components/ui/switch";
import type { PortalGames } from "@/lib/portal";

/** Where the user adds the portal to their games, and removes it. */
export function PortalGamesSettings({
  games,
  goTo,
}: {
  games: PortalGames;
  /** Whether to scroll here and move focus here when it appears. */
  goTo: boolean;
}) {
  const { list, busy, error } = games;
  const heading = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    if (!goTo) return;
    heading.current?.scrollIntoView();
    heading.current?.focus({ preventScroll: true });
  }, [goTo]);

  return (
    <section aria-labelledby="portal-games-heading" className="max-w-xl">
      <h2
        id="portal-games-heading"
        ref={heading}
        tabIndex={-1}
        className="scroll-mt-8 outline-none font-display text-4xl font-semibold tracking-tight text-balance"
      >
        Games that use the portal
      </h2>
      <div className="mt-4 space-y-3 leading-relaxed text-muted-foreground">
        <p>
          Turn on the Skylanders games you play. They use the Skylauncher portal however
          you open Dolphin. If a game is already running, restart it.
        </p>
        <p>
          Skylauncher saves this in Dolphin's settings for each game. Dolphin's own emulated
          portal is off in the games you turn on.
        </p>
      </div>
      {error && (
        <p role="alert" className="mt-5 leading-relaxed text-destructive">
          {error}
        </p>
      )}
      {list && (
        <ul className="mt-6 divide-y border-y">
          {list.map(({ id, name, usesPortal }) => (
            <li key={id}>
              <label className="flex items-center justify-between gap-4 py-3">
                <span className="font-medium">{name}</span>
                <Switch
                  checked={usesPortal}
                  // Keeps keyboard focus in place, unlike turning it off while saving.
                  readOnly={busy}
                  onCheckedChange={(checked) => void games.set(id, checked)}
                />
              </label>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

import { useState } from "react";
import { DolphinSetup } from "@/components/dolphin-setup";
import { Portal } from "@/components/portal";
import { Button } from "@/components/ui/button";
import { useDolphin, type Dolphin } from "@/lib/dolphin";

type View = "library" | "settings";

export function App() {
  const dolphin = useDolphin();
  const [view, setView] = useState<View>("library");

  // Nothing else works without Dolphin, so setup takes over until it's ready.
  if (dolphin.status?.state !== "ready") {
    return (
      <main className="mx-auto grid min-h-screen max-w-5xl items-center px-8 py-12">
        <DolphinSetup dolphin={dolphin} heading="h1" />
      </main>
    );
  }

  return (
    <div className="mx-auto flex min-h-screen max-w-5xl flex-col px-8">
      <header className="flex items-center justify-between py-5">
        <p className="font-display text-lg font-semibold">Skylauncher</p>
        <nav className="-mr-4 flex">
          <NavButton current={view === "library"} onClick={() => setView("library")}>
            Library
          </NavButton>
          <NavButton current={view === "settings"} onClick={() => setView("settings")}>
            Settings
          </NavButton>
        </nav>
      </header>
      <main className="flex flex-1 flex-col pt-6 pb-12">
        {view === "library" ? (
          <Library dolphin={dolphin} />
        ) : (
          <>
            <h1 className="sr-only">Settings</h1>
            <DolphinSetup dolphin={dolphin} heading="h2" />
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

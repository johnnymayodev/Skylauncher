import type { ReactNode } from "react";
import { Portal } from "@/components/portal";
import { Button } from "@/components/ui/button";
import type { Dolphin } from "@/lib/dolphin";
import { cn } from "@/lib/utils";

/** Shows where Dolphin is and lets the user fix it. Used for first-run setup and in Settings. */
export function DolphinSetup({
  dolphin,
  heading: Heading,
}: {
  dolphin: Dolphin;
  heading: "h1" | "h2";
}) {
  const { status, pending, error, opened } = dolphin;
  const busy = pending !== null;

  const accept = (
    <Button onClick={dolphin.acceptDetected} disabled={busy}>
      Use this copy
    </Button>
  );
  const open = (variant: "default" | "outline") => (
    <Button variant={variant} onClick={dolphin.open} disabled={busy}>
      {pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
    </Button>
  );
  const choose = (variant: "default" | "outline", label = "Choose Dolphin") => (
    <Button variant={variant} onClick={dolphin.choose} disabled={busy}>
      {label}
    </Button>
  );
  const recover = (
    <>
      {choose("default")}
      <Button variant="outline" onClick={dolphin.getDolphin} disabled={busy}>
        Get Dolphin
      </Button>
      <Button variant="ghost" onClick={dolphin.check} disabled={busy}>
        {pending === "check" ? "Looking…" : "Look again"}
      </Button>
    </>
  );

  let title: string;
  let body: ReactNode;
  let actions: ReactNode = null;

  switch (status?.state) {
    case undefined:
      title = error ? "Dolphin couldn't be checked" : "Looking for Dolphin";
      body = error ? null : <p>Checking the usual places on this computer.</p>;
      actions = error ? recover : null;
      break;
    case "ready":
      title = "Dolphin is ready";
      body = (
        <>
          <p>Skylauncher runs your games with this copy.</p>
          <FilePath path={status.path} />
        </>
      );
      actions = (
        <>
          {open("default")}
          {choose("outline", "Choose another")}
        </>
      );
      break;
    case "detected":
      title = "Found Dolphin";
      body = (
        <>
          <p>Skylauncher will run your Skylanders games with this copy.</p>
          <FilePath path={status.path} />
        </>
      );
      actions = (
        <>
          {accept}
          {choose("outline", "Choose another")}
          {open("outline")}
        </>
      );
      break;
    case "missing":
      title = "Dolphin has moved";
      body = (
        <>
          <p>It's no longer here:</p>
          <FilePath path={status.savedPath} />
          {status.detected ? (
            <>
              <p>There's another copy here:</p>
              <FilePath path={status.detected} />
            </>
          ) : (
            <p>Choose its new location, or download it again.</p>
          )}
        </>
      );
      actions = status.detected ? (
        <>
          {accept}
          {choose("outline", "Choose another")}
          {open("outline")}
        </>
      ) : (
        recover
      );
      break;
    case "notFound":
      title = "Set up Dolphin";
      body = (
        <>
          <p>
            Skylauncher runs your Skylanders games with the Dolphin emulator, and
            it isn't in any of the usual places on this computer.
          </p>
          <p>
            If you already have it, choose where it is. If not, download it from
            the Dolphin website, then come back here.
          </p>
        </>
      );
      actions = recover;
      break;
  }

  const lit = status?.state === "ready" || status?.state === "detected";

  return (
    <div
      className={cn(
        "grid items-center gap-x-16 gap-y-10 md:grid-cols-[minmax(0,1fr)_minmax(0,24rem)]",
        !status && !error && "animate-appear-late",
      )}
    >
      <div className="max-w-xl">
        <div role="status">
          <Heading className="font-display text-4xl font-semibold tracking-tight text-balance">
            {title}
          </Heading>
          <div className="mt-4 space-y-3 leading-relaxed text-muted-foreground">
            {body}
          </div>
        </div>
        {actions && <div className="mt-8 flex flex-wrap gap-3">{actions}</div>}
        {error && (
          <p role="alert" className="mt-5 leading-relaxed text-destructive">
            {error}
          </p>
        )}
        {opened && (
          <p role="status" className="mt-5 text-muted-foreground">
            Dolphin opened.
          </p>
        )}
      </div>
      <Portal lit={lit} className="w-full max-w-sm max-md:-order-1 max-md:max-w-48" />
    </div>
  );
}

function FilePath({ path }: { path: string }) {
  return <p className="text-sm wrap-anywhere text-foreground select-text">{path}</p>;
}

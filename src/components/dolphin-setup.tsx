import type { ReactNode } from "react";
import { SetupPanel } from "@/components/setup-panel";
import { Button } from "@/components/ui/button";
import type { Dolphin } from "@/lib/dolphin";

/** Shows where Dolphin is and lets the user fix it. Used for first-run setup and in Settings. */
export function DolphinSetup({
  dolphin,
  heading,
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
  const open = (variant: "default" | "secondary") => (
    <Button variant={variant} onClick={dolphin.open} disabled={busy}>
      {pending === "open" ? "Opening Dolphin…" : "Open Dolphin"}
    </Button>
  );
  const choose = (variant: "default" | "secondary", label = "Choose Dolphin") => (
    <Button variant={variant} onClick={dolphin.choose} disabled={busy}>
      {label}
    </Button>
  );
  const recover = (
    <>
      {choose("default")}
      <Button variant="secondary" onClick={dolphin.getDolphin} disabled={busy}>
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
          {choose("secondary", "Choose another")}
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
          {choose("secondary", "Choose another")}
          {open("secondary")}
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
          {choose("secondary", "Choose another")}
          {open("secondary")}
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
    <SetupPanel
      heading={heading}
      title={title}
      body={body}
      actions={actions}
      error={error}
      note={opened ? "Dolphin is open." : null}
      lit={lit}
      className={!status && !error ? "animate-appear-late" : undefined}
    />
  );
}

function FilePath({ path }: { path: string }) {
  return <p className="text-sm wrap-anywhere text-foreground select-text">{path}</p>;
}

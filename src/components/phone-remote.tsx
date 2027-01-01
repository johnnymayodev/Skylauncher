import { Dialog } from "@base-ui/react/dialog";
import { Button } from "@/components/ui/button";
import { usePhoneRemote } from "@/lib/portal";

/** Turns a phone's browser into the portal's controls, by a QR code to scan. */
export function PhoneRemote() {
  const { status, busy, error, start, stop } = usePhoneRemote();

  return (
    <Dialog.Root>
      <Dialog.Trigger render={<Button variant="secondary" />}>
        {status ? "Phone remote is on" : "Use your phone"}
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 bg-black/60" />
        <Dialog.Viewport className="fixed inset-0 grid place-items-center p-4">
          <Dialog.Popup className="w-[min(26rem,calc(100vw-2rem))] rounded-xl border bg-background p-5 outline-none">
            <Dialog.Title className="text-xl font-semibold tracking-tight">
              Use your phone
            </Dialog.Title>
            {status ? (
              <>
                <Dialog.Description className="mt-1 text-sm leading-relaxed text-pretty text-muted-foreground">
                  Scan this with your phone's camera to place, swap and remove figures from
                  there. Your phone has to be on the same Wi-Fi as this PC.
                </Dialog.Description>
                <Code modules={status.code} />
                <p className="text-center text-xs wrap-anywhere text-muted-foreground select-text">
                  {status.url}
                </p>
                <p role="status" className="mt-3 text-center text-sm">
                  {status.phones === 0
                    ? "No phone is using it yet."
                    : status.phones === 1
                      ? "1 phone is using it."
                      : `${status.phones} phones are using it.`}
                </p>
              </>
            ) : (
              <Dialog.Description className="mt-1 text-sm leading-relaxed text-pretty text-muted-foreground">
                Your phone's browser becomes the portal's controls: scan a code, then place,
                swap and remove figures from there. Anyone on your Wi-Fi who has the code can
                do the same until you turn it off. Windows may ask whether Skylauncher may be
                reached from your network: choose Allow.
              </Dialog.Description>
            )}
            {error && (
              <p role="alert" className="mt-3 text-sm leading-relaxed text-destructive">
                {error}
              </p>
            )}
            <div className="mt-5 flex flex-wrap items-center justify-end gap-2">
              {status ? (
                <>
                  <Button variant="secondary" size="sm" disabled={busy} onClick={stop}>
                    Turn off
                  </Button>
                  <Dialog.Close render={<Button size="sm" />}>Done</Dialog.Close>
                </>
              ) : (
                <>
                  <Dialog.Close render={<Button variant="secondary" size="sm" />}>
                    Cancel
                  </Dialog.Close>
                  <Button size="sm" disabled={busy} onClick={start}>
                    Turn on
                  </Button>
                </>
              )}
            </div>
          </Dialog.Popup>
        </Dialog.Viewport>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** A QR code. Always dark on white, with the empty edge that cameras need to find it. */
function Code({ modules }: { modules: boolean[][] }) {
  const EDGE = 4;
  const size = modules.length + 2 * EDGE;
  const dark = modules
    .flatMap((row, y) => row.map((isDark, x) => (isDark ? `M${x + EDGE} ${y + EDGE}h1v1h-1z` : "")))
    .join("");
  return (
    <svg
      role="img"
      aria-label="QR code with the address for your phone"
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
      className="mx-auto my-4 w-56 rounded-lg bg-white"
    >
      <path d={dark} fill="#000" />
    </svg>
  );
}

import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Button } from "@/components/ui/button";
import type { Driver } from "@/lib/portal";

/** Removes the portal's driver, once the user has confirmed it. */
export function RemoveDriver({ driver, size }: { driver: Driver; size?: "sm" }) {
  return (
    <AlertDialog.Root>
      <AlertDialog.Trigger
        render={<Button variant="secondary" size={size} disabled={driver.busy} />}
      >
        Remove the driver
      </AlertDialog.Trigger>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className="fixed inset-0 bg-black/60" />
        <AlertDialog.Popup className="fixed top-1/2 left-1/2 w-[min(28rem,calc(100vw-2rem))] -translate-1/2 rounded-xl border bg-background p-5 outline-none">
          <AlertDialog.Title className="text-lg font-semibold">
            Remove the driver?
          </AlertDialog.Title>
          <AlertDialog.Description className="mt-1.5 text-sm text-pretty text-muted-foreground">
            The portal and any other program that uses this driver will stop working. You'll
            need to restart your PC.
          </AlertDialog.Description>
          <div className="mt-5 flex justify-end gap-2">
            <AlertDialog.Close render={<Button variant="secondary" size="sm" />}>
              Cancel
            </AlertDialog.Close>
            <AlertDialog.Close render={<Button size="sm" />} onClick={driver.remove}>
              Remove
            </AlertDialog.Close>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}

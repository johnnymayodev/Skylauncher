import { useState, type ReactNode } from "react";
import { RemoveDriver } from "@/components/remove-driver";
import { SetupPanel } from "@/components/setup-panel";
import { Button } from "@/components/ui/button";
import type { Driver, DriverChange, DriverStep } from "@/lib/portal";

export const driverSteps: Record<DriverChange, Partial<Record<DriverStep, string>>> = {
  install: {
    downloading: "Downloading the driver. It's about 26 MB.",
    checking: "Checking that the download is the genuine driver.",
    approval: "Choose Yes when Windows asks for permission.",
    working:
      "Installing the driver. Your mouse, keyboard and other USB devices may stop for a moment.",
  },
  remove: {
    approval: "Choose Yes when Windows asks for permission.",
    working:
      "Removing the driver. Your mouse, keyboard and other USB devices may stop for a moment.",
  },
};

/** Installs the portal's driver, and helps when it doesn't work. Shown until the portal is ready. */
export function PortalSetup({ driver }: { driver: Driver }) {
  const { status, busy, error } = driver;
  const [checkedAt, setCheckedAt] = useState<string | null>(null);

  const checkAgain = (
    <Button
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
  const remove = <RemoveDriver driver={driver} />;

  const notOurs = (
    <p>
      Skylauncher didn't install this driver, so it won't remove it. If no other program
      needs it, you can remove USBip in Windows Settings under Installed apps.
    </p>
  );

  let title: string;
  let body: ReactNode = null;
  let actions: ReactNode = null;

  switch (status?.state) {
    case undefined:
      title = error ? "The portal couldn't be checked" : "Checking the portal";
      actions = error ? checkAgain : null;
      break;
    case "unsupported":
      title = "The Skylauncher portal needs Windows";
      body = <p>It works on Windows PCs with an Intel or AMD processor.</p>;
      break;
    case "notInstalled":
      title = "Set up the Skylauncher portal";
      body = (
        <>
          <p>
            Place, swap and remove figures from Skylauncher while you play. This is
            optional, and everything else works without it.
          </p>
          <p>
            The portal needs a free USB driver, usbip-win2 by Vadym Hrynchyshyn.
            Skylauncher downloads it, Windows asks for permission, and a restart
            finishes the job. The permission prompt names Cloudyne Systems, the company
            that signs it.
          </p>
          <h3 className="pt-2 font-medium text-foreground">Before you install it</h3>
          <ul className="list-disc space-y-2 pl-5">
            <li>
              While the driver is installed, any program on this PC can plug in
              virtual USB devices without asking you. You can remove the driver in
              Settings at any time.
            </li>
            <li>
              Your mouse, keyboard and other USB devices may stop for a moment. Let
              any copying to a USB drive finish first.
            </li>
          </ul>
        </>
      );
      actions = (
        <Button onClick={driver.install} disabled={busy}>
          Install the driver
        </Button>
      );
      break;
    case "changing":
      title =
        status.change === "install" ? "Installing the driver" : "Removing the driver";
      body = <p>{driverSteps[status.change][status.step]}</p>;
      break;
    case "restartNeeded":
      title =
        status.change === "install"
          ? "Restart to finish setup"
          : "Restart to finish removing the driver";
      body = (
        <>
          <p>
            {status.change === "install"
              ? "The driver is installed. The portal will be ready after your PC restarts."
              : "The driver is removed. Windows clears away the last of it when your PC restarts."}
          </p>
          <p>
            Save your work first. If you restart later, choose Restart in the Start
            menu, because Shut down isn't always enough.
          </p>
        </>
      );
      actions = (
        <Button onClick={driver.restart} disabled={busy}>
          Restart now
        </Button>
      );
      break;
    case "ready":
    case "locked":
      return null;
    case "notResponding":
      title = "The portal's driver isn't responding";
      body = (
        <>
          <p>
            Restart your PC, then check again.
            {status.removable &&
              " If that doesn't help, remove the driver and set it up again."}
          </p>
          {!status.removable && notOurs}
          <p className="text-foreground wrap-anywhere select-text">{status.reason}</p>
        </>
      );
      actions = (
        <>
          {checkAgain}
          {status.removable && remove}
        </>
      );
      break;
  }

  return (
    <SetupPanel
      title={title}
      body={body}
      actions={actions}
      error={error}
      // Without this, a check that comes to the same result looks like nothing happened.
      note={
        checkedAt && status?.state === "notResponding"
          ? `Checked again at ${checkedAt}. It still isn't responding.`
          : null
      }
      className={!status && !error ? "animate-appear-late" : undefined}
    />
  );
}

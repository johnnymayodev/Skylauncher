import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

/** Mirrors `DolphinStatus` in src-tauri/src/dolphin.rs. */
export type DolphinStatus =
  | { state: "ready"; path: string }
  | { state: "detected"; path: string }
  | { state: "missing"; savedPath: string; detected: string | null }
  | { state: "notFound" };

export type DolphinAction = "check" | "accept" | "choose" | "open" | "download";

export type Dolphin = ReturnType<typeof useDolphin>;

export function useDolphin() {
  /** `null` until the first check finishes. */
  const [status, setStatus] = useState<DolphinStatus | null>(null);
  const [pending, setPending] = useState<DolphinAction | null>("check");
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState(false);

  const run = useCallback(
    async (action: DolphinAction, work: () => Promise<void>) => {
      setPending(action);
      setError(null);
      setOpened(false);
      try {
        await work();
      } catch (cause) {
        // Commands reject with a message written for the user.
        setError(String(cause));
      } finally {
        setPending(null);
      }
    },
    [],
  );

  const check = useCallback(
    () =>
      run("check", async () => {
        setStatus(await invoke<DolphinStatus>("dolphin_status"));
      }),
    [run],
  );

  useEffect(() => {
    void check();
  }, [check]);

  return {
    status,
    pending,
    error,
    opened,
    check,
    acceptDetected: () =>
      run("accept", async () => {
        setStatus(await invoke<DolphinStatus>("use_detected_dolphin"));
      }),
    choose: () =>
      run("choose", async () => {
        const chosen = await invoke<DolphinStatus | null>("choose_dolphin");
        if (chosen) setStatus(chosen);
      }),
    open: () =>
      run("open", async () => {
        try {
          await invoke("launch_dolphin");
          setOpened(true);
        } finally {
          // The saved copy may have been moved or deleted since the last check.
          setStatus(await invoke<DolphinStatus>("dolphin_status"));
        }
      }),
    getDolphin: () =>
      run("download", () => invoke("open_dolphin_download_page")),
  };
}

/** Whether Dolphin is open. `null` until it's known. */
export function useDolphinOpen() {
  const [open, setOpen] = useState<boolean | null>(null);
  useEffect(() => {
    let stopped = false;
    const look = async () => {
      try {
        const now = await invoke<boolean>("is_dolphin_open");
        if (!stopped) setOpen(now);
      } catch {
        // Only a hint depends on this, so the last answer stays.
      }
    };
    void look();
    // Windows doesn't say when another program opens or closes.
    const timer = setInterval(look, 1000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, []);
  return open;
}

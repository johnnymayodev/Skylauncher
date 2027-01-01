import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { PortalGame } from "@/lib/portal";

/** Mirrors `DolphinStatus` in src-tauri/src/dolphin.rs. */
export type DolphinStatus =
  | { state: "ready"; path: string }
  | { state: "detected"; path: string }
  | { state: "missing"; savedPath: string; detected: string | null }
  | { state: "notFound" };

export type DolphinAction = "check" | "accept" | "choose" | "open" | "play" | "download";

/** Mirrors `PlayResult` in src-tauri/src/commands.rs. */
export type PlayResult = {
  portalGames: PortalGame[] | null;
  portalReady: boolean;
};

export type Dolphin = ReturnType<typeof useDolphin>;

export function useDolphin() {
  /** `null` until the first check finishes. */
  const [status, setStatus] = useState<DolphinStatus | null>(null);
  const [pending, setPending] = useState<DolphinAction | null>("check");
  /** The game that `pending` or `error` is about, if they're about one. */
  const [actionGame, setActionGame] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState(false);

  const run = useCallback(
    async (
      action: DolphinAction,
      work: () => Promise<void>,
      game: string | null = null,
    ) => {
      setPending(action);
      setActionGame(game);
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
    actionGame,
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
          await invoke("open_dolphin");
          setOpened(true);
        } finally {
          // The saved copy may have been moved or deleted since the last check.
          setStatus(await invoke<DolphinStatus>("dolphin_status"));
        }
      }),
    play: async (id: string) => {
      let result: PlayResult | null = null;
      await run(
        "play",
        async () => {
          try {
            result = await invoke<PlayResult>("play_game", { id });
          } finally {
            // The saved copy may have been moved or deleted since the last check.
            setStatus(await invoke<DolphinStatus>("dolphin_status"));
          }
        },
        id,
      );
      return result;
    },
    getDolphin: () =>
      run("download", () => invoke("open_dolphin_download_page")),
  };
}

/** Mirrors `RunningDolphin` in src-tauri/src/dolphin.rs. */
export type RunningDolphin = { open: boolean; game: string | null };

/** Whether Dolphin is open, and which Skylanders game it's running. `null` until it's known. */
export function useRunningDolphin() {
  const [running, setRunning] = useState<RunningDolphin | null>(null);
  useEffect(() => {
    let stopped = false;
    const look = async () => {
      try {
        const now = await invoke<RunningDolphin>("running_dolphin");
        // Keeping the same object when nothing changed saves drawing the app each time.
        if (!stopped) {
          setRunning((last) =>
            last?.open === now.open && last.game === now.game ? last : now,
          );
        }
      } catch {
        // Only hints and pictures depend on this, so the last answer stays.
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
  return running;
}

const LAST_GAME = "last-game";

/** The game that's running, or the one that ran last. `null` if there hasn't been one. */
export function useLastGame(running: RunningDolphin | null) {
  const [last, setLast] = useState(() => localStorage.getItem(LAST_GAME));
  const game = running?.game ?? null;
  if (game !== null && game !== last) setLast(game);
  useEffect(() => {
    if (last !== null) localStorage.setItem(LAST_GAME, last);
  }, [last]);
  return [last, setLast] as const;
}

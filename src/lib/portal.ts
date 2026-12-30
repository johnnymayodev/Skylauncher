import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { useCommands } from "@/lib/commands";

/** Mirrors `PortalState` in src-tauri/src/portal/mod.rs. */
export type PortalState = {
  connection: "unplugged" | "connecting" | "connected";
  problem: string | null;
  inGame: boolean;
  light: [red: number, green: number, blue: number] | null;
  figures: PlacedFigure[];
  saveError: string | null;
};

export type PlacedFigure = { slot: number; id: string; name: string; character: number };

/** Mirrors `FigureLibrary` in src-tauri/src/figures.rs. */
export type FigureLibrary =
  | { state: "noFolder" }
  | { state: "unavailable"; folder: string }
  | { state: "ready"; folder: string; figures: FigureFile[] };

export type FigureFile = {
  id: string;
  name: string;
  group: string | null;
  usable: boolean;
  /** Who it is, as a number that games know them by. */
  character: number | null;
};

/** Mirrors `PortalGame` in src-tauri/src/games.rs. */
export type PortalGame = { id: string; name: string; usesPortal: boolean };

/** Mirrors `DriverStatus` in src-tauri/src/driver/mod.rs. */
export type DriverStatus =
  | { state: "unsupported" }
  | { state: "notInstalled" }
  | { state: "changing"; change: DriverChange; step: DriverStep }
  | { state: "restartNeeded"; change: DriverChange }
  | { state: "ready"; version: string; removable: boolean }
  | { state: "locked"; version: string }
  | { state: "notResponding"; version: string; reason: string; removable: boolean };

export type DriverChange = "install" | "remove";
export type DriverStep = "downloading" | "checking" | "approval" | "working";

/** A value that Rust sends again whenever it changes. */
function useLive<T>(command: string, event: string) {
  /** `null` until the first answer. */
  const [value, setValue] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setValue(await invoke<T>(command));
      setError(null);
    } catch (cause) {
      setError(String(cause));
    }
  }, [command]);

  useEffect(() => {
    // Listening comes first, so that no change is missed in between.
    const listening = listen<T>(event, ({ payload }) => {
      setValue(payload);
      setError(null);
    });
    void listening.then(refresh, refresh);
    return () => void listening.then((stop) => stop());
  }, [event, refresh]);

  return { value, error, refresh };
}

export type Driver = ReturnType<typeof useDriver>;

/** The optional USB driver that the portal needs. */
export function useDriver() {
  const { value: status, error: checkError, refresh } =
    useLive<DriverStatus>("driver_status", "driver-changed");
  const { busy, error, run } = useCommands();
  return {
    status,
    busy,
    error: error ?? checkError,
    check: () => run(refresh),
    install: () => run(() => invoke("install_driver")),
    remove: () => run(() => invoke("remove_driver")),
    restart: () => run(() => invoke("restart_computer")),
  };
}

export type SkylauncherPortal = ReturnType<typeof useSkylauncherPortal>;

export function useSkylauncherPortal() {
  const { value: state, error: loadError } =
    useLive<PortalState>("portal_state", "portal-changed");
  const { busy, error, run } = useCommands();
  return {
    state,
    busy,
    error: error ?? loadError,
    plugIn: () => run(() => invoke("plug_in_portal")),
    unplug: () => run(() => invoke("unplug_portal")),
    place: (id: string) => run(() => invoke("place_figure", { id })),
    swap: (slot: number, id: string) =>
      run(() => invoke("swap_figure", { slot, id })),
    remove: (slot: number) => run(() => invoke("remove_figure", { slot })),
  };
}

export type PortalGames = ReturnType<typeof usePortalGames>;

/** Which games use the portal. `dolphinPath` is `null` while there's no Dolphin to ask. */
export function usePortalGames(dolphinPath: string | null) {
  /** `null` until the first answer. */
  const [list, setList] = useState<PortalGame[] | null>(null);
  const { busy, error, run } = useCommands();

  useEffect(() => {
    if (dolphinPath === null) return;
    const look = () =>
      run(async () => setList(await invoke<PortalGame[]>("portal_games")));
    void look();
    // Dolphin's settings may have changed while its window was in use.
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [dolphinPath, run]);

  return {
    list,
    busy,
    error,
    set: (id: string, usesPortal: boolean) =>
      run(async () =>
        setList(await invoke<PortalGame[]>("set_portal_game", { id, usesPortal })),
      ),
  };
}

export type FigurePictures = ReturnType<typeof useFigurePictures>;

/**
 * Finds a character's picture. It's `null` while they're still being read, and `undefined`
 * if there is none. `dolphinPath` is `null` while there's no Dolphin to ask.
 */
export function useFigurePictures(dolphinPath: string | null) {
  /** By character number. */
  const [pictures, setPictures] = useState<Record<string, string | undefined> | null>(null);
  const complete = pictures !== null && Object.keys(pictures).length > 0;

  useEffect(() => {
    if (dolphinPath === null || complete) return;
    const look = () =>
      invoke<Record<string, string>>("figure_pictures").then(setPictures, () =>
        // Everything works without them, and the Library shows what's wrong with Dolphin.
        setPictures({}),
      );
    void look();
    // The game may have been added while another window was in use.
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [dolphinPath, complete]);

  return (character: number | null) =>
    pictures === null ? null : character === null ? undefined : pictures[character];
}

export function useFigureLibrary() {
  const [library, setLibrary] = useState<FigureLibrary | null>(null);
  const { busy, error, run } = useCommands();

  useEffect(() => {
    const look = () =>
      run(async () => setLibrary(await invoke<FigureLibrary>("figure_library")));
    void look();
    // Files may have been added or moved while another window was in use.
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [run]);

  return {
    library,
    busy,
    error,
    chooseFolder: () =>
      run(async () => {
        const chosen = await invoke<FigureLibrary | null>("choose_figures_folder");
        if (chosen) setLibrary(chosen);
      }),
  };
}

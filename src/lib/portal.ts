import { convertFileSrc, invoke } from "@tauri-apps/api/core";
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

export type PlacedFigure = {
  slot: number;
  id: string;
  name: string;
  character: number;
  model: string;
  /** What the real figure stands on, if that's known. */
  base: FigureBase | null;
};

export type Element =
  | "air"
  | "earth"
  | "fire"
  | "water"
  | "magic"
  | "tech"
  | "life"
  | "undead"
  | "light"
  | "dark"
  | "kaos";

/** Whether it's one of Trap Team's traps, from the number that games know it by. */
export function isTrap(character: number | null) {
  return character !== null && character >= 210 && character <= 220;
}

/** Mirrors `Base` in src-tauri/src/models/base.rs. */
export type FigureBase = {
  element: Element;
  /** The game whose color its plastic has. */
  plastic: "spyrosAdventure" | "giants" | "swapForce" | "trapTeam" | "elite";
};

/** Mirrors `FigureLibrary` in src-tauri/src/figures.rs. */
export type FigureLibrary =
  | { state: "unavailable"; folder: string }
  | { state: "ready"; folder: string; isDefault: boolean; figures: FigureFile[] };

/** Mirrors `CatalogFigure` in src-tauri/src/catalog.rs. */
export type CatalogFigure = {
  character: number;
  name: string;
  element: Element;
  model: string;
};

/** Mirrors `CreatedFigure` in src-tauri/src/figures.rs. */
export type CreatedFigure = {
  library: FigureLibrary;
  id: string;
  name: string;
};

/** Mirrors `ImportedFigures` in src-tauri/src/figures.rs. */
export type ImportedFigures = {
  library: FigureLibrary;
  added: number;
  alreadyHere: number;
  skipped: string[];
};

/** Mirrors `ExportedFigures` in src-tauri/src/figures.rs. */
export type ExportedFigures = {
  exported: number;
};

export type FigureFile = {
  id: string;
  name: string;
  group: string | null;
  usable: boolean;
  /** Who it is, as a number that games know them by. */
  character: number | null;
  /** The name of its picture in `ModelStatus`, if one was made. */
  model: string | null;
  /** What the real figure stands on, if that's known. */
  base: FigureBase | null;
};

/** Mirrors `ModelStatus` in src-tauri/src/models/mod.rs. */
export type ModelStatus = {
  games: { id: string; found: boolean; used: boolean }[];
  pictures: string[];
  /** The names of the pictures that have a 3D model too. */
  models: string[];
  madeAt: number;
  outdated: boolean;
  /** `total` is zero while the game is being read. */
  making: { game: string; done: number; total: number } | null;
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

/** Mirrors `CompanionStatus` in src-tauri/src/companion/mod.rs. */
export type CompanionStatus = {
  /** The address for the phone, with the key. */
  url: string;
  /** That address as a QR code, row by row. `true` is dark. */
  code: boolean[][];
  phones: number;
};

/** The page that a phone's browser controls the portal from. */
export function useCompanion() {
  /** `null` while it's off. */
  const { value: status, error: loadError } =
    useLive<CompanionStatus | null>("companion_status", "companion-changed");
  const { busy, error, run } = useCommands();
  return {
    status,
    busy,
    error: error ?? loadError,
    start: () => run(() => invoke("start_companion")),
    stop: () => run(() => invoke("stop_companion")),
  };
}

export type PlayPortal = ReturnType<typeof usePlayPortal>;

/** Whether Play gets the portal ready too, or only starts the game. */
export function usePlayPortal() {
  /** `null` until the first answer. */
  const [on, setOn] = useState<boolean | null>(null);
  const { busy, error, run } = useCommands();

  useEffect(() => {
    void run(async () => setOn(await invoke<boolean>("play_uses_portal")));
  }, [run]);

  return {
    on,
    busy,
    error,
    set: (usesPortal: boolean) =>
      run(async () => {
        await invoke("set_play_uses_portal", { usesPortal });
        setOn(usesPortal);
      }),
  };
}

export type PortalGames = ReturnType<typeof usePortalGames>;

/**
 * Which games use the portal. `dolphinPath` is `null` while there's no Dolphin to ask, and
 * `running` is the ID of the game that's running.
 */
export function usePortalGames(dolphinPath: string | null, running: string | null) {
  /** `null` until the first answer. */
  const [list, setList] = useState<PortalGame[] | null>(null);
  /** The running game, if it was changed since it started, and what it started with. */
  const [changed, setChanged] = useState<Omit<PortalGame, "name"> | null>(null);
  if (changed && changed.id !== running) setChanged(null);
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
    sync: setList,
    /** Whether the game is running with another setting, because it only reads it as it starts. */
    needsRestart: ({ id, usesPortal }: PortalGame) =>
      changed?.id === id && changed.usesPortal !== usesPortal,
    set: (id: string, usesPortal: boolean) =>
      run(async () => {
        setList(await invoke<PortalGame[]>("set_portal_game", { id, usesPortal }));
        if (id === running) setChanged((first) => first ?? { id, usesPortal: !usesPortal });
      }),
  };
}

export type FigureModels = ReturnType<typeof useFigureModels>;

/** The pictures and models of whole figures that the user can make from their own game. */
export function useFigureModels() {
  const { value: status, error: loadError, refresh } =
    useLive<ModelStatus>("figure_models", "figure-models-changed");
  const { busy, error, run } = useCommands();

  useEffect(() => {
    // The game may have been added while another window was in use.
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);

  return {
    status,
    busy,
    error: error ?? loadError,
    make: () => run(() => invoke("make_figure_models")),
    remove: () => run(() => invoke("remove_figure_models")),
  };
}

/** `null` while it's not known yet, and `undefined` if there is none. */
export type Picture =
  | { url: string; whole: boolean; /** The address of its 3D model. */ model?: string }
  | null
  | undefined;

export type FigurePictures = ReturnType<typeof useFigurePictures>;

/**
 * Finds a figure's picture: the whole figure if the user has made those, or else its
 * portrait from the game.
 */
export function useFigurePictures(models: FigureModels, dolphinPath: string | null) {
  const portrait = usePortraits(dolphinPath);
  const { status, error } = models;

  return ({ character, model }: Pick<FigureFile, "character" | "model">): Picture => {
    if (status === null && error === null) return null;
    // A version that has no picture of its own looks like the usual one here.
    const name = [model, model?.replace(/-(special|legendary)$/, "")].find(
      (name) => name != null && status?.pictures.includes(name),
    );
    if (status && name) {
      // The time makes the window load it again when it was made again.
      const url = (file: string) => `${convertFileSrc(file, "figures")}?made=${status.madeAt}`;
      return {
        url: url(name),
        whole: true,
        model: status.models.includes(name) ? url(`${name}.glb`) : undefined,
      };
    }
    const url = portrait(character);
    return typeof url === "string" ? { url, whole: false } : url;
  };
}

/** By character number. `dolphinPath` is `null` while there's no Dolphin to ask. */
function usePortraits(dolphinPath: string | null) {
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

export function useFigureCatalog() {
  const [figures, setFigures] = useState<CatalogFigure[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<CatalogFigure[]>("figure_catalog").then(setFigures, (cause) =>
      setError(String(cause)),
    );
  }, []);

  return { figures, error };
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
    resetFolder: () =>
      run(async () => {
        setLibrary(await invoke<FigureLibrary>("reset_figures_folder"));
      }),
    /** `model` is the one that it has in the catalog. */
    createFigure: async (model: string) => {
      const created = await invoke<CreatedFigure>("create_figure", { model });
      setLibrary(created.library);
      return created;
    },
    importFigures: async () => {
      const imported = await invoke<ImportedFigures | null>("import_figures");
      if (imported) setLibrary(imported.library);
      return imported;
    },
    deleteFigure: async (id: string) => {
      const next = await invoke<FigureLibrary>("delete_figure", { id });
      setLibrary(next);
      return next;
    },
    exportFigure: (id: string) => invoke<string | null>("export_figure", { id }),
    exportAllFigures: () => invoke<ExportedFigures | null>("export_all_figures"),
  };
}

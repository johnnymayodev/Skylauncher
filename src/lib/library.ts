import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import giants from "@/assets/covers/giants.jpg";
import spyrosAdventure from "@/assets/covers/spyros-adventure.jpg";
import superchargers from "@/assets/covers/superchargers.jpg";
import swapForce from "@/assets/covers/swap-force.jpg";
import trapTeam from "@/assets/covers/trap-team.jpg";
import { useCommands } from "@/lib/commands";

/** Mirrors `GameLibrary` in src-tauri/src/library.rs. */
export type GameLibrary = {
  games: LibraryGame[];
  folders: string[];
  unavailable: string[];
};

export type LibraryGame = { id: string; name: string; found: boolean };

/** The Skylanders games, and which ones Dolphin has. */
export function useGameLibrary(dolphinOpen: boolean) {
  /** `null` until the first answer. */
  const [library, setLibrary] = useState<GameLibrary | null>(null);
  const [error, setError] = useState<string | null>(null);

  const lastLook = useRef(0);

  const look = useCallback(async () => {
    // A slow answer from before must not replace a newer one.
    const id = ++lastLook.current;
    try {
      const found = await invoke<GameLibrary>("game_library");
      if (id !== lastLook.current) return;
      setLibrary(found);
      // Not any sooner, so that a message doesn't go away and come back each time.
      setError(null);
    } catch (cause) {
      // Commands reject with a message written for the user.
      if (id === lastLook.current) setError(String(cause));
    }
  }, []);

  useEffect(() => {
    void look();
    // Games may have been added or moved while another window was in use.
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
    // Dolphin saves its folders as it closes, which can be after this window has focus.
  }, [look, dolphinOpen]);

  return { library, error, look };
}

/** By game ID, as in `GAMES` in src-tauri/src/games.rs. */
const COVERS: Record<string, string | undefined> = {
  SSP: spyrosAdventure,
  SKY: giants,
  SVX: swapForce,
  SK8: trapTeam,
  SKN: superchargers,
};

export type GameCovers = ReturnType<typeof useGameCovers>;

/** The games' covers, which the user can replace with their own pictures. */
export function useGameCovers() {
  /** The user's own, by game ID. */
  const [own, setOwn] = useState<Record<string, string | undefined>>({});
  /** The game that `error` is about, or `null` if it's about all of them. */
  const [changedGame, setChangedGame] = useState<string | null>(null);
  const { busy, error, run } = useCommands();

  const change = (id: string, work: () => Promise<void>) => {
    setChangedGame(id);
    return run(work);
  };

  useEffect(() => {
    void run(async () => setOwn(await invoke("own_covers")));
  }, [run]);

  return {
    busy,
    errorFor: (id: string) => (changedGame === null || changedGame === id ? error : null),
    picture: (id: string) => own[id] ?? COVERS[id],
    isOwn: (id: string) => own[id] !== undefined,
    choose: (id: string) =>
      change(id, async () => {
        const picture = await invoke<string | null>("choose_cover", { id });
        if (picture) setOwn((all) => ({ ...all, [id]: picture }));
      }),
    reset: (id: string) =>
      change(id, async () => {
        await invoke("reset_cover", { id });
        setOwn((all) => ({ ...all, [id]: undefined }));
      }),
  };
}

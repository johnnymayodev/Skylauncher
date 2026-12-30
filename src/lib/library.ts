import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import giants from "@/assets/covers/giants.jpg";
import spyrosAdventure from "@/assets/covers/spyros-adventure.jpg";
import superchargers from "@/assets/covers/superchargers.jpg";
import swapForce from "@/assets/covers/swap-force.jpg";
import trapTeam from "@/assets/covers/trap-team.jpg";
import { useCommands } from "@/lib/commands";
import { useDolphinOpen } from "@/lib/dolphin";

/** Mirrors `GameLibrary` in src-tauri/src/library.rs. */
export type GameLibrary = {
  games: LibraryGame[];
  folders: string[];
  unavailable: string[];
};

export type LibraryGame = { id: string; name: string; found: boolean };

/** The Skylanders games, and which ones Dolphin has. */
export function useGameLibrary() {
  /** `null` until the first answer. */
  const [library, setLibrary] = useState<GameLibrary | null>(null);
  const { error, run } = useCommands();
  const dolphinOpen = useDolphinOpen() === true;

  useEffect(() => {
    let stopped = false;
    const look = () =>
      run(async () => {
        const found = await invoke<GameLibrary>("game_library");
        if (!stopped) setLibrary(found);
      });
    void look();
    // Games may have been added or moved while another window was in use.
    window.addEventListener("focus", look);
    return () => {
      stopped = true;
      window.removeEventListener("focus", look);
    };
    // Dolphin saves its folders as it closes, which can be after this window has focus.
  }, [run, dolphinOpen]);

  return { library, error, dolphinOpen };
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
  const { busy, error, run } = useCommands();

  useEffect(() => {
    void run(async () => setOwn(await invoke("own_covers")));
  }, [run]);

  return {
    busy,
    error,
    picture: (id: string) => own[id] ?? COVERS[id],
    isOwn: (id: string) => own[id] !== undefined,
    choose: (id: string) =>
      run(async () => {
        const picture = await invoke<string | null>("choose_cover", { id });
        if (picture) setOwn((all) => ({ ...all, [id]: picture }));
      }),
    reset: (id: string) =>
      run(async () => {
        await invoke("reset_cover", { id });
        setOwn((all) => ({ ...all, [id]: undefined }));
      }),
  };
}

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useCommands } from "@/lib/commands";
import { useDolphinOpen } from "@/lib/dolphin";

/** Mirrors `GameLibrary` in src-tauri/src/library.rs. */
export type GameLibrary = {
  games: { id: string; name: string; found: boolean }[];
  folders: string[];
  unavailable: string[];
};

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

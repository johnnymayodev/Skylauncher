import { useCallback, useEffect, useState } from "react";
import { useCommands } from "@/lib/commands";
import type { FigureFile, FigurePictures, PortalState } from "@/lib/portal";

/** From the QR code. Skylauncher answers nothing but the page itself without it. */
const key = new URLSearchParams(location.search).get("k") ?? "";

function address(path: string) {
  return `${path}?k=${encodeURIComponent(key)}`;
}

/** Asks Skylauncher on the PC. Fails with a message written for the user, as commands do. */
async function ask<T>(path: string, body?: object): Promise<T> {
  let response: Response;
  try {
    response = await fetch(address(path), {
      method: body ? "POST" : "GET",
      body: body && JSON.stringify(body),
    });
  } catch {
    throw "Your PC can't be reached.";
  }
  const answer = await response.json();
  if (!response.ok) throw new Refused(answer.error);
  return answer;
}

/** Skylauncher's own answer that something can't be done. */
class Refused {
  constructor(readonly message: string) {}
  toString() {
    return this.message;
  }
}

/** Runs `look` now, and again whenever the phone shows the page again. */
function useLook(look: () => void) {
  useEffect(() => {
    look();
    const again = () => {
      if (!document.hidden) look();
    };
    document.addEventListener("visibilitychange", again);
    return () => document.removeEventListener("visibilitychange", again);
  }, [look]);
}

/** The portal on the PC, with the same actions as `useSkylauncherPortal`. */
export function usePhonePortal() {
  /** `null` until the first answer. */
  const [state, setState] = useState<PortalState | null>(null);
  /** Why the PC can't be heard from, if it can't. */
  const [trouble, setTrouble] = useState<string | null>(null);
  /** Goes up whenever the figures in the folder on the PC change. */
  const [figuresChange, setFiguresChange] = useState(0);
  const { busy, error, run } = useCommands();

  useEffect(() => {
    const news = new EventSource(address("/api/events"));
    news.onmessage = ({ data }) => {
      setState(JSON.parse(data));
      setTrouble(null);
    };
    news.addEventListener("figures", () => setFiguresChange((count) => count + 1));
    news.onerror = () => {
      setTrouble("Looking for your PC…");
      ask("/api/state").catch((cause) => {
        if (!(cause instanceof Refused)) return;
        // A new code has a new key, and this one won't work again.
        news.close();
        setState(null);
        setTrouble("This page has stopped working. Scan the code in Skylauncher again.");
      });
    };
    return () => news.close();
  }, []);

  const change = (path: string, body: object) =>
    run(async () => {
      setState(await ask<PortalState>(path, body));
      // A short buzz, on phones that can.
      navigator.vibrate?.(12);
    });
  return {
    state,
    trouble,
    busy,
    error,
    figuresChange,
    place: (id: string) => change("/api/place", { id }),
    swap: (slot: number, id: string) => change("/api/swap", { slot, id }),
    remove: (slot: number) => change("/api/remove", { slot }),
  };
}

/** A Skylanders game, by its ID as in src-tauri/src/games.rs. */
type RunningGame = { id: string; name: string };

/**
 * The game that's running on the PC, looked up again when `inGame` changes. `undefined` until
 * the first answer.
 */
export function useRunningGame(inGame: boolean | undefined) {
  const [game, setGame] = useState<RunningGame | null>();
  const look = useCallback(() => {
    // The portal's state says whether it's in use, so the name can be missing.
    ask<RunningGame | null>("/api/game").then(setGame, () =>
      setGame((known) => known ?? null),
    );
  }, []);
  useLook(look);
  useEffect(look, [look, inGame]);
  return game;
}

/**
 * The figures in the folder on the PC. `null` until the first answer. `placed` are the IDs
 * of the figures on the portal, which may have been added since the last look. `change` is
 * the portal's `figuresChange`.
 */
export function usePhoneFigures(placed: string[], change: number) {
  const [figures, setFigures] = useState<FigureFile[] | null>(null);
  const look = useCallback(() => {
    ask<FigureFile[]>("/api/figures").then(setFigures, () => {});
  }, []);
  useLook(look);
  useEffect(look, [look, change]);
  const isMissing =
    figures !== null && placed.some((id) => !figures.some((figure) => figure.id === id));
  useEffect(() => {
    if (isMissing) look();
  }, [isMissing, look]);
  return figures;
}

type KnownPictures = {
  /** The names of the pictures of whole figures, as in `ModelStatus`. */
  pictures: string[];
  models: string[];
  madeAt: number;
  /** The characters that the game has a portrait of. */
  portraits: number[];
};

/** Finds a figure's picture among the ones that Skylauncher has, as `useFigurePictures` does. */
export function usePhonePictures(): FigurePictures {
  const [known, setKnown] = useState<KnownPictures | null>(null);
  const [failed, setFailed] = useState(false);
  const look = useCallback(() => {
    ask<KnownPictures>("/api/pictures").then(setKnown, () => setFailed(true));
  }, []);
  useLook(look);

  return ({ character, model }) => {
    if (!known) return failed ? undefined : null;
    // A version that has no picture of its own looks like the usual one here.
    const name = [model, model?.replace(/-(special|legendary)$/, "")].find(
      (name) => name != null && known.pictures.includes(name),
    );
    if (name) {
      // The time makes the phone load it again when it was made again.
      const url = (file: string) => `${address(`/made/${file}`)}&made=${known.madeAt}`;
      return {
        url: url(name),
        whole: true,
        model: known.models.includes(name) ? url(`${name}.glb`) : undefined,
      };
    }
    return character !== null && known.portraits.includes(character)
      ? { url: address(`/portrait/${character}`), whole: false }
      : undefined;
  };
}

import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import spyrosAdventure from "@/assets/portals/spyros-adventure.glb?url";
import { initials } from "@/components/figure-picture";
import type { FigureBase, FigurePictures, Picture, PlacedFigure } from "@/lib/portal";
import { PortalScene } from "@/lib/portal-scene";
import { cn } from "@/lib/utils";

/** By element. */
const BASES = import.meta.glob<string>("/src/assets/bases/*.glb", {
  query: "?url",
  import: "default",
  eager: true,
});
const PLASTIC: Record<FigureBase["plastic"], number[]> = {
  spyrosAdventure: [0.62, 0.86, 0.08],
  giants: [1, 0.5, 0.04],
  swapForce: [0.05, 0.56, 0.93],
  trapTeam: [0.9, 0.1, 0.12],
  elite: [0.85, 0.62, 0.18],
};

/** Pixels on each side of the flat pictures. */
const PICTURE = 512;

/**
 * The portal from Spyro's Adventure in 3D, with the figures on it. Users can turn it.
 * `onFail` is called when this PC can't show it.
 */
export function Portal3D({
  lit,
  color,
  figures,
  pictures,
  onFail,
  className,
}: {
  lit: boolean;
  /** The light's color, if a game has set one. */
  color: [red: number, green: number, blue: number] | null;
  figures: PlacedFigure[];
  pictures: FigurePictures;
  onFail: () => void;
  className?: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [scene, setScene] = useState<PortalScene | null>(null);
  const [turned, setTurned] = useState(0);
  const pointer = useRef<{ x: number; y: number; time: number } | null>(null);

  useEffect(() => {
    let scene: PortalScene;
    try {
      scene = new PortalScene(box.current!, onFail);
    } catch {
      onFail();
      return;
    }
    void scene.load(spyrosAdventure);
    setScene(scene);
    return () => scene.close();
  }, [onFail]);

  // The theme's color is in CSS, so it's read from there, and again when the theme changes.
  const hue = color?.join(" ");
  useEffect(() => {
    if (!scene) return;
    const set = () => scene.setLight(lit, toLight(color, box.current!));
    set();
    const dark = matchMedia("(prefers-color-scheme: dark)");
    dark.addEventListener("change", set);
    return () => dark.removeEventListener("change", set);
  }, [scene, lit, hue]);

  const standers = figures.map(({ slot, id, ...figure }) => {
    const picture = pictures(figure);
    // The address changes when the pictures are ready or made again.
    const key = `${slot} ${id} ${picture === null ? "" : (picture?.model ?? picture?.url)}`;
    return {
      key,
      model: picture?.model ?? null,
      base: figure.base && {
        model: BASES[`/src/assets/bases/${figure.base.element}.glb`],
        color: PLASTIC[figure.base.plastic],
      },
      picture: () => flat(figure.name, picture),
    };
  });
  const latest = useRef(standers);
  useEffect(() => {
    latest.current = standers;
  });
  const keys = standers.map(({ key }) => key).join("\n");
  useEffect(() => scene?.setFigures(latest.current), [scene, keys]);

  const move = (event: PointerEvent) => {
    const from = pointer.current;
    if (!from || !scene) return;
    const { clientX: x, clientY: y, timeStamp: time } = event;
    const width = box.current!.clientWidth;
    scene.drag((x - from.x) / width, (y - from.y) / width, (time - from.time) / 1000);
    pointer.current = { x, y, time };
  };
  const release = (event: PointerEvent) => {
    if (!pointer.current || !scene) return;
    scene.release((event.timeStamp - pointer.current.time) / 1000);
    pointer.current = null;
    setTurned(scene.turned);
  };
  const press = (event: KeyboardEvent) => {
    const step = { ArrowLeft: -15, ArrowDown: -15, ArrowRight: 15, ArrowUp: 15 }[event.key];
    if (!scene || (step === undefined && event.key !== "Home")) return;
    event.preventDefault();
    if (step === undefined) scene.reset();
    else scene.turnBy(step);
    setTurned(scene.turned);
  };

  return (
    <div
      ref={box}
      role="slider"
      tabIndex={0}
      aria-label="Turn the portal"
      aria-valuemin={0}
      aria-valuemax={359}
      aria-valuenow={turned}
      aria-valuetext={`${turned}°`}
      className={cn(
        // The text color is where the light's color is read from.
        "relative cursor-grab text-(--portal-light) touch-pan-y rounded-md outline-none select-none focus-visible:ring-3 focus-visible:ring-ring active:cursor-grabbing",
        className,
      )}
      onPointerDown={(event) => {
        if (event.button !== 0 || !scene) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        pointer.current = { x: event.clientX, y: event.clientY, time: event.timeStamp };
        scene.hold();
      }}
      onPointerMove={move}
      onPointerUp={release}
      onPointerCancel={release}
      onDoubleClick={() => {
        scene?.reset();
        setTurned(0);
      }}
      onKeyDown={press}
    />
  );
}

/** From 0 to 1. Games dim the light in ways that would look off, so it's at full strength. */
function toLight(color: number[] | null, element: Element) {
  if (!color) {
    const canvas = new OffscreenCanvas(1, 1).getContext("2d")!;
    canvas.fillStyle = getComputedStyle(element).color;
    canvas.fillRect(0, 0, 1, 1);
    color = [...canvas.getImageData(0, 0, 1, 1).data.slice(0, 3)];
  }
  const brightest = Math.max(...color, 1);
  return color.map((part) => part / brightest);
}

/** What `FigurePicture` shows, for a figure that has no model. */
async function flat(name: string, picture: Picture) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = PICTURE;
  const draw = canvas.getContext("2d")!;
  const image = picture ? await load(picture.url) : null;
  if (picture?.whole && image) {
    const scale = PICTURE / Math.max(image.naturalWidth, image.naturalHeight);
    const [width, height] = [image.naturalWidth * scale, image.naturalHeight * scale];
    draw.drawImage(image, (PICTURE - width) / 2, PICTURE - height, width, height);
    return canvas;
  }
  const middle = PICTURE / 2;
  const circle = (radius: number, color: string) => {
    draw.beginPath();
    draw.arc(middle, middle, radius, 0, 2 * Math.PI);
    draw.fillStyle = color;
    draw.fill();
  };
  circle(middle - 2, "#ffffff");
  circle(middle - 22, "#262626");
  if (image) {
    draw.clip();
    draw.drawImage(image, 20, 20, PICTURE - 40, PICTURE - 40);
  } else if (picture === undefined) {
    draw.fillStyle = "#ffffff";
    draw.font = `600 ${PICTURE * 0.34}px "Segoe UI Variable Text", "Segoe UI", system-ui`;
    draw.textAlign = "center";
    const text = initials(name);
    const { actualBoundingBoxAscent: up, actualBoundingBoxDescent: down } = draw.measureText(text);
    draw.fillText(text, middle, middle + (up - down) / 2);
  }
  return canvas;
}

/** `null` if it can't be loaded. */
async function load(url: string) {
  const image = new Image();
  // Otherwise the graphics card isn't allowed to have it.
  image.crossOrigin = "anonymous";
  image.src = url;
  return image.decode().then(
    () => image,
    () => null,
  );
}

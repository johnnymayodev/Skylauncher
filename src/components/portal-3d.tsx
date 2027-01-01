import { Popover } from "@base-ui/react/popover";
import {
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
  type Ref,
  type RefObject,
} from "react";
import { SwapOrRemove } from "@/components/figure-button";
import { CLICK, type Bounded, type Grab, type ShownFigure } from "@/components/figure-drag";
import { initials } from "@/components/figure-picture";
import type { PortalDesign } from "@/components/portal-design";
import { isTrap, type FigureBase, type FigurePictures, type Picture } from "@/lib/portal";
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
 * The portal in 3D, with the figures on it. Users can turn it, click a
 * figure to swap or remove it, and drag figures off it. The keyboard's way to do that is the
 * list of figures.
 * `onFail` is called when this PC can't show it.
 */
export function Portal3D({
  design,
  lit,
  color,
  figures,
  pictures,
  swappingSlot,
  disabled,
  searchBox,
  onSwap,
  onTakeOff,
  onGrab,
  onFail,
  className,
  ref,
}: {
  design: PortalDesign;
  lit: boolean;
  /** The light's color, if a game has set one. */
  color: [red: number, green: number, blue: number] | null;
  figures: ShownFigure[];
  pictures: FigurePictures;
  /** The slot of the figure that's being swapped, which stays outlined. */
  swappingSlot: number | undefined;
  /** Whether figures can't be swapped or removed right now. */
  disabled: boolean;
  searchBox: RefObject<HTMLInputElement | null>;
  onSwap: (slot: number) => void;
  onTakeOff: (slot: number) => void;
  onGrab: Grab;
  onFail: () => void;
  className?: string;
  /** Where the portal is, without the empty space around it. */
  ref: Ref<Bounded>;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [scene, setScene] = useState<PortalScene | null>(null);
  const [turned, setTurned] = useState(0);
  const pointer = useRef<{ x: number; y: number; time: number } | null>(null);
  /** Where the pointer went down, and on which figure, until it's moved too far for a click. */
  const pressed = useRef<{ x: number; y: number; key: string | null } | null>(null);
  /** The key of the figure that the pointer is over. */
  const [over, setOver] = useState<string | null>(null);
  /** The key of the figure that was clicked. */
  const [askingKey, setAskingKey] = useState<string | null>(null);
  // Such as when a figure is dragged from the list.
  if (askingKey !== null && disabled) setAskingKey(null);

  useEffect(() => {
    let scene: PortalScene;
    try {
      scene = new PortalScene(box.current!, onFail);
    } catch {
      onFail();
      return;
    }
    void scene.load(design.model, design.trapSlot);
    setScene(scene);
    return () => scene.close();
  }, [design, onFail]);

  useImperativeHandle(
    ref,
    () => ({
      getBoundingClientRect: () => scene?.bounds ?? box.current!.getBoundingClientRect(),
    }),
    [scene],
  );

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

  const standers = figures.map(({ isPreview, ...placed }) => {
    const { slot, id, ...figure } = placed;
    const picture = pictures(figure);
    // The address changes when the pictures are ready or made again.
    const key = `${slot} ${id} ${picture === null ? "" : (picture?.model ?? picture?.url)}`;
    return {
      key,
      slot,
      name: figure.name,
      model: picture?.model ?? null,
      base: figure.base && {
        model: BASES[`/src/assets/bases/${figure.base.element}.glb`],
        color: PLASTIC[figure.base.plastic],
      },
      picture: () => flat(figure.name, picture),
      isTrap: isTrap(figure.character),
      isPreview,
      placed,
    };
  });
  const latest = useRef(standers);
  useEffect(() => {
    latest.current = standers;
  });
  const keys = standers.map(({ key, isPreview }) => `${key} ${isPreview}`).join("\n");
  useEffect(() => scene?.setFigures(latest.current), [scene, keys]);

  // Looked up each time, so removing the figure also closes the question.
  const asking = standers.find(({ key }) => key === askingKey);
  const outlined = standers
    .filter(
      ({ key, slot }) =>
        key === askingKey || slot === swappingSlot || (key === over && !disabled),
    )
    .map(({ key }) => key)
    .join("\n");
  useEffect(() => scene?.setOutlined(outlined.split("\n")), [scene, outlined]);
  const anchor = useMemo(
    () => ({
      getBoundingClientRect: () =>
        (askingKey !== null && scene?.boundsOf(askingKey)) || box.current!.getBoundingClientRect(),
    }),
    [scene, askingKey],
  );

  const move = (event: PointerEvent) => {
    if (!scene) return;
    const from = pointer.current;
    if (!from) {
      setOver(scene.figureAt(event.clientX, event.clientY));
      return;
    }
    const start = pressed.current;
    if (start && Math.hypot(event.clientX - start.x, event.clientY - start.y) > CLICK) {
      pressed.current = null;
      setAskingKey(null);
    }
    const { clientX: x, clientY: y, timeStamp: time } = event;
    const width = box.current!.clientWidth;
    scene.drag((x - from.x) / width, (y - from.y) / width, (time - from.time) / 1000);
    pointer.current = { x, y, time };
  };
  const release = (event: PointerEvent) => {
    if (pointer.current && scene) {
      scene.release((event.timeStamp - pointer.current.time) / 1000);
      pointer.current = null;
      setTurned(scene.turned);
    }
    const start = pressed.current;
    pressed.current = null;
    if (!start || event.type !== "pointerup") return;
    setAskingKey(start.key === askingKey ? null : start.key);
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
    <>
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
          "relative text-(--portal-light) touch-pan-y rounded-md outline-none select-none focus-visible:ring-3 focus-visible:ring-ring active:cursor-grabbing",
          over !== null && !disabled ? "cursor-pointer" : "cursor-grab",
          className,
        )}
        onPointerDown={(event) => {
          if (event.button !== 0 || !scene) return;
          const { clientX: x, clientY: y } = event;
          // It stops turning, so that a figure doesn't slide away from the pointer.
          scene.hold();
          const key = disabled ? null : scene.figureAt(x, y);
          pressed.current = { x, y, key };
          const figure = standers.find((stander) => stander.key === key);
          if (figure) {
            scene.release(Infinity);
            const onStart = () => {
              pressed.current = null;
              setAskingKey(null);
            };
            onGrab(event, figure.placed, onStart, scene.boundsOf(figure.key));
            return;
          }
          event.currentTarget.setPointerCapture(event.pointerId);
          pointer.current = { x, y, time: event.timeStamp };
        }}
        onPointerMove={move}
        onPointerUp={release}
        onPointerCancel={release}
        onPointerLeave={() => setOver(null)}
        onDoubleClick={() => {
          scene?.reset();
          setTurned(0);
        }}
        onKeyDown={press}
      />
      <Popover.Root
        open={asking !== undefined}
        onOpenChange={(open, { event }) => {
          // Pressing the portal can also turn it or choose another figure, so that's up to
          // `release` and `move`.
          const onPortal = event.target instanceof Node && box.current?.contains(event.target);
          if (!open && !onPortal && !pointer.current) setAskingKey(null);
        }}
      >
        <Popover.Portal>
          {asking && (
            <SwapOrRemove
              // Another figure is another question.
              key={asking.key}
              name={asking.name}
              searchBox={searchBox}
              anchor={anchor}
              onClose={() => setAskingKey(null)}
              onSwap={() => onSwap(asking.slot)}
              onTakeOff={() => onTakeOff(asking.slot)}
            />
          )}
        </Popover.Portal>
      </Popover.Root>
    </>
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

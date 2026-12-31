import {
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import { FigurePicture } from "@/components/figure-picture";
import type { FigurePictures, PlacedFigure } from "@/lib/portal";

/** How many pixels the pointer can move in a click. Anything more is a drag. */
export const CLICK = 4;

/** How many pixels around the portal still count as on it. */
const MARGIN = 24;

/** How many figures fit on the portal, as in src-tauri/src/portal/device.rs. */
const SLOT_COUNT = 16;

/** Something with a place in the window, such as an element. */
export type Bounded = { getBoundingClientRect: () => DOMRect };

/** `slot` is `null` if it isn't on the portal. */
type DraggedFigure = Omit<PlacedFigure, "slot"> & { slot: number | null };

type Drag = {
  figure: DraggedFigure;
  /** Where the pointer was when it started. */
  x: number;
  y: number;
  /** Whether it's on or around the portal. */
  isNear: boolean;
  /** Whether it was let go, and the portal hasn't changed yet. */
  isDropped: boolean;
};

/** `isPreview` means only its outline shows, because letting go is what puts it there. */
export type ShownFigure = PlacedFigure & { isPreview: boolean };

export type Grab = (
  event: ReactPointerEvent,
  figure: DraggedFigure,
  /** Called when it's a drag and not a click. */
  onStart?: () => void,
  /** Where the figure is, if that isn't where the event's element is. */
  bounds?: DOMRect | null,
) => void;

/**
 * Lets users drag figures onto the portal and off it. Nothing changes until they let go, and
 * then `onDrop` tells whether it worked. Clicks do the same, so the keyboard can too.
 */
export function useFigureDrag({
  portal,
  placed,
  onDrop,
}: {
  portal: RefObject<Bounded | null>;
  placed: PlacedFigure[];
  onDrop: (figure: DraggedFigure) => Promise<boolean>;
}) {
  const [drag, setDrag] = useState<Drag | null>(null);
  const picture = useRef<HTMLDivElement>(null);
  const stop = useRef<(() => void) | null>(null);
  const drop = useRef(onDrop);
  useEffect(() => {
    drop.current = onDrop;
  });
  useEffect(() => () => stop.current?.(), []);

  // The portal's news can come a moment after the answer, so the preview stays until then.
  const isDone =
    drag?.isDropped &&
    placed.some(({ id }) => id === drag.figure.id) === (drag.figure.slot === null);
  useEffect(() => {
    if (isDone) setDrag(null);
  }, [isDone]);

  const grab: Grab = (event, figure, onStart, bounds) => {
    if (event.button !== 0 || !event.isPrimary) return;
    stop.current?.();
    const { pointerId, clientX: x, clientY: y } = event;
    const from = bounds ?? event.currentTarget.getBoundingClientRect();
    /** Measured once, because the view of the portal changes as figures come and go. */
    let region: DOMRect | null = null;
    let state: "pressed" | "dragging" | "cancelled" = "pressed";
    let isNear = false;

    const move = (event: PointerEvent) => {
      if (event.pointerId !== pointerId || state === "cancelled") return;
      const { clientX, clientY } = event;
      if (state === "pressed") {
        if (Math.hypot(clientX - x, clientY - y) <= CLICK) return;
        state = "dragging";
        region = portal.current?.getBoundingClientRect() ?? null;
        // Tall figures can stick out above the portal.
        if (region && figure.slot !== null) region = around(region, from);
        onStart?.();
        isNear = isIn(region, clientX, clientY);
        setDrag({ figure, x: clientX, y: clientY, isNear, isDropped: false });
        return;
      }
      if (picture.current) picture.current.style.translate = `${clientX}px ${clientY}px`;
      const next = isIn(region, clientX, clientY);
      if (next === isNear) return;
      isNear = next;
      setDrag((drag) => drag && { ...drag, isNear });
    };
    const cancel = () => {
      state = "cancelled";
      setDrag(null);
    };
    const up = (event: PointerEvent) => {
      if (event.pointerId !== pointerId) return;
      stop.current?.();
      if (state === "pressed") return;
      ignoreClick();
      if (state === "cancelled") return;
      if (isNear !== (figure.slot === null)) {
        setDrag(null);
        return;
      }
      setDrag((drag) => drag && { ...drag, isDropped: true });
      void drop.current(figure).then((worked) => {
        if (!worked) setDrag(null);
      });
    };
    const lost = (event: PointerEvent) => {
      if (event.pointerId !== pointerId) return;
      stop.current?.();
      if (state === "dragging") cancel();
    };
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || state !== "dragging") return;
      event.stopPropagation();
      cancel();
    };
    const scroll = () => {
      if (state === "dragging") region = portal.current?.getBoundingClientRect() ?? null;
    };
    // The window gets these wherever the pointer goes, even outside of it.
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", lost);
    window.addEventListener("keydown", key, true);
    window.addEventListener("scroll", scroll, true);
    stop.current = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", lost);
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("scroll", scroll, true);
      stop.current = null;
    };
  };

  return { drag, picture, grab };
}

/** The figures as they'd be if the user let go now. `replaced` is the slot being swapped. */
export function preview(
  placed: PlacedFigure[],
  drag: Drag | null,
  replaced: number | undefined,
): ShownFigure[] {
  const shown = placed.map((figure) => ({ ...figure, isPreview: false }));
  if (!drag) return shown;
  const { figure, isNear } = drag;
  if (figure.slot !== null) {
    return shown.flatMap((other) =>
      other.id !== figure.id ? other : isNear ? { ...other, isPreview: true } : [],
    );
  }
  if (!isNear || placed.some(({ id }) => id === figure.id)) return shown;
  // It gets the first free slot, and that's before the one it replaces is lifted.
  const slot = Array.from({ length: SLOT_COUNT }, (_, slot) => slot).find((slot) =>
    placed.every((other) => other.slot !== slot),
  );
  if (slot === undefined) return shown;
  return [...shown.filter((other) => other.slot !== replaced), { ...figure, slot, isPreview: true }]
    .sort((a, b) => a.slot - b.slot);
}

/** The picture that follows the pointer. It covers the window, so nothing else reacts. */
export function Dragged({
  drag: { figure, x, y },
  ref,
  pictures,
}: {
  drag: Drag;
  ref: RefObject<HTMLDivElement | null>;
  pictures: FigurePictures;
}) {
  return (
    <div aria-hidden className="fixed inset-0 z-50 cursor-grabbing overflow-hidden select-none">
      <div ref={ref} className="absolute top-0 left-0" style={{ translate: `${x}px ${y}px` }}>
        <FigurePicture
          name={figure.name}
          picture={pictures(figure)}
          className="w-24 -translate-1/2 opacity-85"
          roundClassName="border-[0.14rem] border-white bg-neutral-800 text-white"
        />
      </div>
    </div>
  );
}

function around(a: DOMRect, b: DOMRect) {
  const [left, top] = [Math.min(a.left, b.left), Math.min(a.top, b.top)];
  const [right, bottom] = [Math.max(a.right, b.right), Math.max(a.bottom, b.bottom)];
  return new DOMRect(left, top, right - left, bottom - top);
}

function isIn(region: DOMRect | null, x: number, y: number) {
  return (
    region !== null &&
    x > region.left - MARGIN &&
    x < region.right + MARGIN &&
    y > region.top - MARGIN &&
    y < region.bottom + MARGIN
  );
}

/** Letting go where the drag started is also a click, which comes right after. */
function ignoreClick() {
  const ignore = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };
  window.addEventListener("click", ignore, true);
  setTimeout(() => window.removeEventListener("click", ignore, true));
}

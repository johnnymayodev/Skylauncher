import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { Popover } from "@base-ui/react/popover";
import { useRef, useState, type PointerEvent, type ReactNode, type RefObject } from "react";
import { Button } from "@/components/ui/button";

/** Places a figure, or if it's on the portal already, asks whether to swap or remove it. */
export function FigureButton({
  name,
  label,
  disabled,
  isPlaced,
  searchBox,
  onChoose,
  onSwap,
  onTakeOff,
  onGrab,
  className,
  children,
}: {
  name: string;
  label: string;
  disabled: boolean;
  isPlaced: boolean;
  searchBox: RefObject<HTMLInputElement | null>;
  /** Only for figures that aren't on the portal. */
  onChoose?: () => void;
  onSwap: () => void;
  onTakeOff: () => void;
  /** Called when it's pressed, which could be a drag. That's when to call `onStart`. */
  onGrab?: (event: PointerEvent, onStart: () => void) => void;
  className: string;
  children: ReactNode;
}) {
  const [asking, setAsking] = useState(false);
  // Such as when another figure is dragged.
  if (asking && disabled) setAsking(false);
  return (
    // The button stays the same one when the figure is placed or removed, so it keeps focus.
    <Popover.Root
      open={asking && isPlaced}
      onOpenChange={(open) => {
        if (!open) setAsking(false);
        else if (disabled) return;
        else if (isPlaced) setAsking(true);
        else onChoose?.();
      }}
    >
      <Popover.Trigger
        render={<ButtonPrimitive focusableWhenDisabled disabled={disabled} />}
        aria-label={label}
        aria-haspopup={isPlaced ? "dialog" : undefined}
        aria-expanded={isPlaced ? asking : undefined}
        className={className}
        onPointerDown={(event) => {
          if (!disabled) onGrab?.(event, () => setAsking(false));
        }}
      >
        {children}
      </Popover.Trigger>
      <Popover.Portal>
        <SwapOrRemove
          name={name}
          searchBox={searchBox}
          onClose={() => setAsking(false)}
          onSwap={onSwap}
          onTakeOff={onTakeOff}
        />
      </Popover.Portal>
    </Popover.Root>
  );
}

/** The question itself. It goes in a `Popover.Portal`, so it starts over each time. */
export function SwapOrRemove({
  name,
  searchBox,
  anchor,
  onClose,
  onSwap,
  onTakeOff,
}: {
  name: string;
  searchBox: RefObject<HTMLInputElement | null>;
  /** What it points at, if that isn't the popover's trigger. */
  anchor?: { getBoundingClientRect: () => DOMRect };
  onClose: () => void;
  onSwap: () => void;
  onTakeOff: () => void;
}) {
  /** Whether the search box gets focus next, to look for the figure to swap in. */
  const searchNext = useRef(false);
  return (
    <Popover.Positioner anchor={anchor} sideOffset={6} collisionPadding={8}>
      <Popover.Popup
        // Not on a phone, where the keyboard would cover the figures to choose from.
        finalFocus={() =>
          searchNext.current && !matchMedia("(pointer: coarse)").matches ? searchBox.current : true
        }
        className="max-w-64 rounded-lg border bg-background p-3 text-sm shadow-lg outline-none"
      >
        <Popover.Arrow className="data-[side=bottom]:-top-[5px] data-[side=top]:-bottom-[5px] data-[side=top]:rotate-180">
          <span className="block size-2.5 translate-y-px rotate-45 border-t border-l bg-background" />
        </Popover.Arrow>
        <Popover.Title className="font-medium text-balance wrap-anywhere">
          Swap or remove {name}?
        </Popover.Title>
        <div className="mt-2.5 flex gap-2">
          <Button
            variant="secondary"
            size="sm"
            className="flex-1"
            onClick={() => {
              searchNext.current = true;
              onClose();
              onSwap();
            }}
          >
            Swap
          </Button>
          <Button
            variant="secondary"
            size="sm"
            className="flex-1"
            aria-label="Remove from the portal"
            onClick={() => {
              onClose();
              onTakeOff();
            }}
          >
            Remove
          </Button>
        </div>
      </Popover.Popup>
    </Popover.Positioner>
  );
}

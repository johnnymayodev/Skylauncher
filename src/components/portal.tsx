import { cn } from "@/lib/utils";

/** The Portal of Power, lit when Dolphin is available. Decorative: the text says the same. */
export function Portal({ lit, className }: { lit: boolean; className?: string }) {
  const light = cn(
    "transition-opacity duration-700 motion-reduce:transition-none",
    lit ? "opacity-100" : "opacity-0",
  );

  return (
    <svg viewBox="0 0 400 340" aria-hidden className={className}>
      <defs>
        <linearGradient id="portal-beam" x1="0" y1="1" x2="0" y2="0">
          <stop offset="0" stopColor="var(--portal-light)" stopOpacity="0.75" />
          <stop offset="0.45" stopColor="var(--portal-light)" stopOpacity="0.22" />
          <stop offset="1" stopColor="var(--portal-light)" stopOpacity="0" />
        </linearGradient>
        <radialGradient id="portal-surface">
          <stop offset="0" stopColor="var(--portal-core)" />
          <stop offset="0.55" stopColor="var(--portal-light)" />
          <stop offset="1" stopColor="var(--portal-light)" stopOpacity="0.55" />
        </radialGradient>
      </defs>

      {/* Stone base: a disc with some height, seen from slightly above. */}
      <path
        d="M20 240v26c0 36 81 66 180 66s180-30 180-66v-26z"
        fill="var(--portal-stone-side)"
      />
      <ellipse cx="200" cy="240" rx="180" ry="66" fill="var(--portal-stone)" />

      {/* Eight markers around the rim, one for each element. */}
      <ellipse
        cx="200"
        cy="240"
        rx="156"
        ry="56"
        pathLength="80"
        fill="none"
        stroke="var(--portal-well)"
        strokeWidth="7"
        strokeDasharray="4 6"
        strokeDashoffset="2"
      />
      <ellipse
        cx="200"
        cy="240"
        rx="156"
        ry="56"
        pathLength="80"
        fill="none"
        stroke="var(--portal-light)"
        strokeWidth="7"
        strokeDasharray="4 6"
        strokeDashoffset="2"
        className={light}
      />

      <ellipse cx="200" cy="240" rx="128" ry="45" fill="var(--portal-well)" />
      <g className={light}>
        <ellipse cx="200" cy="240" rx="128" ry="45" fill="url(#portal-surface)" />
        <path
          d="M72 240 48 10h304l-24 230c0 25-57 45-128 45S72 265 72 240z"
          fill="url(#portal-beam)"
        />
      </g>
    </svg>
  );
}

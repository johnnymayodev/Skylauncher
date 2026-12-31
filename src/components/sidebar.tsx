import type { PortalState } from "@/lib/portal";
import { cn } from "@/lib/utils";

export type View = "library" | "portal" | "settings";

const names: Record<View, string> = {
  library: "Library",
  portal: "Portal",
  settings: "Settings",
};

/** Goes between the screens. In a narrow window it's a bar at the top. */
export function Sidebar({
  views,
  current,
  portal,
  onGo,
}: {
  views: View[];
  current: View;
  /** `null` until the portal is set up. */
  portal: PortalState | null;
  onGo: (view: View) => void;
}) {
  return (
    <header className="flex min-h-0 items-center gap-2 border-b px-4 py-2.5 md:flex-col md:items-stretch md:border-r md:border-b-0 md:px-3 md:pt-6 md:pb-4">
      <p className="text-lg font-semibold md:px-3">Skylauncher</p>
      <nav className="flex gap-0.5 max-md:ml-auto md:mt-4 md:flex-col">
        {views.map((view) => (
          <button
            key={view}
            type="button"
            aria-current={view === current ? "page" : undefined}
            onClick={() => onGo(view)}
            className={cn(
              "rounded-md px-3 py-2 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring",
              view === current
                ? "bg-muted font-semibold"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {names[view]}
          </button>
        ))}
      </nav>
      {portal && (
        <button
          type="button"
          onClick={() => onGo("portal")}
          className="mt-auto flex items-baseline gap-2.5 rounded-md px-3 py-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring max-md:hidden"
        >
          <span
            aria-hidden
            className={cn(
              "size-2 shrink-0 rounded-full",
              portal.connection === "connected" ? "bg-primary" : "bg-muted-foreground",
            )}
          />
          <span className="min-w-0">
            <span className="block font-semibold">{connections[portal.connection]}</span>
            <span className="block text-muted-foreground wrap-anywhere">
              {portal.figures.map(({ name }) => name).join(", ") || "No figures on it"}
            </span>
          </span>
        </button>
      )}
    </header>
  );
}

const connections: Record<PortalState["connection"], string> = {
  connected: "Portal plugged in",
  connecting: "Plugging in…",
  unplugged: "Portal unplugged",
};

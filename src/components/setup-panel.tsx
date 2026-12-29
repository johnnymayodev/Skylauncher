import type { ReactNode } from "react";
import { Portal } from "@/components/portal";
import { cn } from "@/lib/utils";

/** One thing to set up: what state it's in, and what the user can do about it. */
export function SetupPanel({
  heading: Heading,
  title,
  body,
  actions,
  error,
  note,
  lit,
  className,
}: {
  heading: "h1" | "h2";
  title: string;
  body: ReactNode;
  actions?: ReactNode;
  error: string | null;
  /** Confirms that something worked. */
  note?: string | null;
  lit: boolean;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "grid items-center gap-x-16 gap-y-10 md:grid-cols-[minmax(0,1fr)_minmax(0,24rem)]",
        className,
      )}
    >
      <div className="max-w-xl">
        <div role="status">
          <Heading className="font-display text-4xl font-semibold tracking-tight text-balance">
            {title}
          </Heading>
          <div className="mt-4 space-y-3 leading-relaxed text-muted-foreground">
            {body}
          </div>
        </div>
        {actions && <div className="mt-8 flex flex-wrap gap-3">{actions}</div>}
        {error && (
          <p role="alert" className="mt-5 leading-relaxed text-destructive">
            {error}
          </p>
        )}
        {note && (
          <p role="status" className="mt-5 text-muted-foreground">
            {note}
          </p>
        )}
      </div>
      <Portal lit={lit} className="w-full max-w-sm max-md:-order-1 max-md:max-w-48" />
    </div>
  );
}

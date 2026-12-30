import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** One thing to set up: what state it's in, and what the user can do about it. */
export function SetupPanel({
  heading: Heading,
  title,
  body,
  actions,
  error,
  note,
  className,
}: {
  heading: "h1" | "h2";
  title: string;
  body: ReactNode;
  actions?: ReactNode;
  error: string | null;
  /** Confirms that something worked. */
  note?: string | null;
  className?: string;
}) {
  return (
    <div className={cn("max-w-xl", className)}>
      <div role="status">
        <Heading className="text-4xl font-semibold tracking-tight text-balance">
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
  );
}

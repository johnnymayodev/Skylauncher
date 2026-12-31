import type { ReactNode, Ref } from "react";
import { cn } from "@/lib/utils";

/** Settings that belong together, in a box under a title. */
export function SettingsSection({
  title,
  description,
  error,
  headingRef,
  children,
}: {
  title: string;
  /** What the section is for, when its rows don't say. */
  description?: string;
  error?: string | null;
  /** To move focus here. */
  headingRef?: Ref<HTMLHeadingElement>;
  children: ReactNode;
}) {
  return (
    <section>
      <div className="px-4">
        <h2
          ref={headingRef}
          tabIndex={headingRef ? -1 : undefined}
          className="scroll-mt-6 text-lg font-semibold outline-none"
        >
          {title}
        </h2>
        {description && (
          <p className="mt-0.5 max-w-2xl text-sm text-pretty text-muted-foreground">
            {description}
          </p>
        )}
        {error && <SettingsError>{error}</SettingsError>}
      </div>
      <div className="mt-2.5 divide-y rounded-xl border bg-muted/15">{children}</div>
    </section>
  );
}

/** One setting: its name and what it does, with its control beside them. */
export function SettingsRow({
  title,
  description,
  status,
  error,
  control,
  toggle = false,
  children,
}: {
  title: string;
  description?: string;
  /** What it's set to, or how it's doing. */
  status?: ReactNode;
  error?: string | null;
  control?: ReactNode;
  /** Whether the control is a switch, which a click anywhere on the row then turns. */
  toggle?: boolean;
  /** Goes below, across the whole row. */
  children?: ReactNode;
}) {
  const Row = toggle ? "label" : "div";
  const Title = toggle ? "span" : "h3";
  return (
    <Row className="@container block px-4 py-3.5">
      <div
        className={cn(
          "flex gap-x-8 gap-y-3",
          toggle ? "items-center" : "flex-col @lg:flex-row @lg:items-center",
        )}
      >
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <Title className="block font-medium">{title}</Title>
          {description && (
            <p className="max-w-2xl text-sm text-pretty text-muted-foreground">{description}</p>
          )}
          {/* Always there, so that screen readers notice when it changes. */}
          <div role="status" className="text-sm wrap-anywhere select-text empty:hidden">
            {status}
          </div>
          {error && <SettingsError>{error}</SettingsError>}
        </div>
        {control && <div className="flex shrink-0 flex-wrap gap-2">{control}</div>}
      </div>
      {children}
    </Row>
  );
}

function SettingsError({ children }: { children: string }) {
  return (
    <p role="alert" className="mt-1 text-sm wrap-anywhere text-destructive">
      {children}
    </p>
  );
}

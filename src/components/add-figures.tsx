import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { Dialog } from "@base-ui/react/dialog";
import { useState } from "react";
import { FigurePicture } from "@/components/figure-picture";
import { Button } from "@/components/ui/button";
import type {
  CatalogFigure,
  CreatedFigure,
  Element,
  FigurePictures,
  ImportedFigures,
} from "@/lib/portal";

const ELEMENTS: { id: Element; label: string }[] = [
  { id: "air", label: "Air" },
  { id: "earth", label: "Earth" },
  { id: "fire", label: "Fire" },
  { id: "water", label: "Water" },
  { id: "magic", label: "Magic" },
  { id: "tech", label: "Tech" },
  { id: "life", label: "Life" },
  { id: "undead", label: "Undead" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
  { id: "kaos", label: "Kaos" },
];

const ELEMENT_LABELS = Object.fromEntries(ELEMENTS.map(({ id, label }) => [id, label])) as Record<
  Element,
  string
>;

/** Summarizes an import result into a status message and an optional warning for skipped files. */
export function describeImport({ added, alreadyHere, skipped }: ImportedFigures) {
  let notice: string | null = null;
  if (added > 0 && alreadyHere > 0) {
    notice = `Imported ${added} ${added === 1 ? "figure" : "figures"}. ${alreadyHere} ${alreadyHere === 1 ? "was" : "were"} already in your figures folder.`;
  } else if (added > 0) {
    notice = `Imported ${added} ${added === 1 ? "figure" : "figures"}.`;
  } else if (alreadyHere > 0) {
    notice =
      alreadyHere === 1
        ? "That file is already in your figures folder."
        : "Those files are already in your figures folder.";
  }

  let warning: string | null = null;
  if (skipped.length === 1) {
    warning = `Couldn't import ${skipped[0]}: it isn't a valid figure file.`;
  } else if (skipped.length > 1) {
    warning = `Couldn't import ${skipped.length} files because they aren't valid figure files: ${skipped.join(", ")}.`;
  }

  return { notice, warning };
}

/** Lets the user create figures and traps from the catalog or import `.sky` files. */
export function AddFigures({
  open,
  onOpenChange,
  catalog,
  catalogError,
  owned,
  pictures,
  onCreate,
  onImport,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  catalog: CatalogFigure[] | null;
  catalogError: string | null;
  /** Number of usable figures already in the collection, by picture/model name. */
  owned: Map<string, number>;
  pictures: FigurePictures;
  onCreate: (model: string) => Promise<CreatedFigure>;
  onImport: () => Promise<ImportedFigures | null>;
}) {
  const [search, setSearch] = useState("");
  const [elements, setElements] = useState<Set<Element>>(() => new Set());
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleOpenChange = (next: boolean) => {
    if (!next) {
      setSearch("");
      setElements(new Set());
      setNotice(null);
      setError(null);
    }
    onOpenChange(next);
  };

  const toggleElement = (id: Element) => {
    setElements((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const add = async (model: string) => {
    setBusy(true);
    setError(null);
    try {
      const created = await onCreate(model);
      setNotice(`Added ${created.name}.`);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  };

  const importFiles = async () => {
    setBusy(true);
    setError(null);
    try {
      const result = await onImport();
      if (!result) return;
      const summary = describeImport(result);
      setNotice(summary.notice);
      setError(summary.warning);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  };

  const wanted = search.trim().toLowerCase();
  const found = (catalog ?? []).filter(
    (figure) =>
      (elements.size === 0 || elements.has(figure.element)) &&
      (`${figure.name} ${ELEMENT_LABELS[figure.element]}`.toLowerCase().includes(wanted)),
  );

  return (
    <Dialog.Root open={open} onOpenChange={handleOpenChange}>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 bg-black/60" />
        <Dialog.Viewport className="fixed inset-0 grid place-items-center p-4">
          <Dialog.Popup className="@container flex h-[min(46rem,calc(100dvh-2rem))] w-[min(56rem,calc(100vw-2rem))] flex-col rounded-xl border bg-background p-5 outline-none">
          <div className="flex shrink-0 flex-wrap items-start justify-between gap-3">
            <div className="min-w-0">
              <Dialog.Title className="text-xl font-semibold tracking-tight">
                Add figures
              </Dialog.Title>
              <Dialog.Description className="mt-1 text-sm text-muted-foreground">
                Add Spyro's Adventure figures and Trap Team traps to your collection, or import
                .sky files.
              </Dialog.Description>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                disabled={busy}
                onClick={() => void importFiles()}
              >
                Import .sky files
              </Button>
              <Dialog.Close render={<Button size="sm" />}>Done</Dialog.Close>
            </div>
          </div>

          <div className="mt-4 flex shrink-0 flex-wrap gap-2">
            <input
              type="search"
              aria-label="Search Skylanders"
              placeholder="Search"
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              className="h-9 w-full rounded-md border bg-transparent px-3 text-sm outline-none placeholder:text-muted-foreground focus-visible:ring-3 focus-visible:ring-ring"
            />
            {ELEMENTS.map(({ id, label }) => (
              <Button
                key={id}
                size="sm"
                variant="secondary"
                aria-pressed={elements.has(id)}
                className="aria-pressed:bg-foreground aria-pressed:text-background aria-pressed:hover:not-aria-disabled:bg-foreground/85"
                onClick={() => toggleElement(id)}
              >
                {label}
              </Button>
            ))}
          </div>

          {catalog === null && catalogError === null ? (
            <p className="mt-4 flex-1 text-sm text-muted-foreground">Loading figures…</p>
          ) : found.length === 0 ? (
            <p className="mt-4 flex-1 text-sm text-muted-foreground">
              {wanted ? `No Skylanders match "${search.trim()}".` : "No Skylanders here."}
            </p>
          ) : (
            <ul className="-mx-1.5 mt-3 grid min-h-0 flex-1 grid-cols-2 auto-rows-[13rem] content-start items-start gap-x-2 gap-y-2 overflow-y-scroll p-1.5 @lg:grid-cols-4 @3xl:grid-cols-6">
              {found.map((figure) => {
                const count = owned.get(figure.model) ?? 0;
                const picture = pictures(figure);
                if (count > 0) {
                  return (
                    <li key={figure.model} className="min-w-0">
                      <div className="flex h-full w-full flex-col items-center justify-start rounded-md p-2 text-center select-none">
                        <FigurePicture
                          name={figure.name}
                          picture={picture}
                          className="size-24 shrink-0 rounded-md outline-2 outline-offset-2 outline-primary"
                          roundClassName="rounded-full"
                        />
                        <span className="mt-2 text-sm leading-snug font-medium wrap-anywhere">
                          {figure.name}
                        </span>
                        <span className="text-xs leading-snug text-primary">
                          {count === 1 ? "In collection" : `${count} in collection`}
                        </span>
                        <Button
                          variant="ghost"
                          size="sm"
                          aria-label={`Add another ${figure.name}`}
                          disabled={busy}
                          onClick={() => void add(figure.model)}
                          className="mt-1 h-7 px-2 text-xs"
                        >
                          Add another
                        </Button>
                      </div>
                    </li>
                  );
                }
                return (
                  <li key={figure.model} className="min-w-0">
                    <ButtonPrimitive
                      focusableWhenDisabled
                      aria-label={`Add ${figure.name}`}
                      disabled={busy}
                      onClick={() => void add(figure.model)}
                      className="group flex h-full w-full flex-col items-center justify-start rounded-md p-2 text-center outline-none select-none hover:not-aria-disabled:bg-muted focus-visible:ring-3 focus-visible:ring-ring"
                    >
                      <FigurePicture
                        name={figure.name}
                        picture={picture}
                        className="size-24 shrink-0"
                        roundClassName="rounded-full group-hover:group-not-aria-disabled:bg-background"
                      />
                      <span className="mt-2 text-sm leading-snug font-medium wrap-anywhere">
                        {figure.name}
                      </span>
                      <span className="text-xs leading-snug text-muted-foreground">
                        {ELEMENT_LABELS[figure.element]}
                      </span>
                    </ButtonPrimitive>
                  </li>
                );
              })}
            </ul>
          )}

          <div className="mt-3 flex min-h-5 shrink-0 items-center text-sm">
            {(error ?? catalogError) ? (
              <p role="alert" className="text-destructive">
                {error ?? catalogError}
              </p>
            ) : (
              notice && (
                <p role="status" className="text-muted-foreground">
                  {notice}
                </p>
              )
            )}
          </div>
          </Dialog.Popup>
        </Dialog.Viewport>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

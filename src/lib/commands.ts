import { useCallback, useState } from "react";

/** Runs commands one at a time and keeps the message of one that failed. */
export function useCommands() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = useCallback(async (work: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await work();
      return true;
    } catch (cause) {
      // Commands reject with a message written for the user.
      setError(String(cause));
      return false;
    } finally {
      setBusy(false);
    }
  }, []);
  return { busy, error, run };
}

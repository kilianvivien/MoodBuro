import { useCallback, useEffect, useRef, useState } from "react";
import { message, type Listing, type Site } from "../ipc";

/** Cached metadata older than this is refreshed when its view opens. */
export const STALE_SECONDS = 10 * 60;

/** Organisations never refreshed, or refreshed longer than `STALE_SECONDS` ago. */
export function staleSites(
  ids: readonly string[],
  refreshed: Listing<unknown>["refreshed"],
  now: number,
): string[] {
  return ids.filter((id) => {
    const at = refreshed.find((r) => r.siteId === id)?.refreshedAt;
    return at === undefined || now - at > STALE_SECONDS;
  });
}

/**
 * A cached, account-bound list (courses, agenda) with a refresh per organisation.
 * The cache shows at once; stale or missing organisations refresh in the background.
 * One organisation failing leaves the others, and the cached rows, in place.
 */
export function useListing<T>(
  sites: readonly Site[],
  load: () => Promise<Listing<T>>,
  refreshSite: (id: string) => Promise<void>,
) {
  const [listing, setListing] = useState<Listing<T> | null>(null);
  const [refreshing, setRefreshing] = useState<readonly string[]>([]);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [loadError, setLoadError] = useState<string | null>(null);
  const alive = useRef(true);
  /** The organisation set whose first load succeeded, or is in progress. */
  const initialized = useRef<string | null>(null);
  /** Only the newest load may replace the list, whatever order answers arrive in. */
  const generation = useRef(0);
  const ids = sites.map((site) => site.id).join("\n");

  const reload = useCallback(async () => {
    const request = ++generation.current;
    const current = () => alive.current && request === generation.current;
    try {
      const next = await load();
      if (current()) {
        setListing(next);
        setLoadError(null);
      }
      return next;
    } catch (cause) {
      if (current()) setLoadError(message(cause));
      return null;
    }
  }, [load]);

  const refresh = useCallback(
    async (only?: readonly string[]) => {
      const targets = only ?? ids.split("\n").filter(Boolean);
      if (targets.length === 0) return;
      setRefreshing((current) => [...new Set([...current, ...targets])]);
      await Promise.all(
        targets.map(async (id) => {
          let failure: string | null = null;
          try {
            await refreshSite(id);
          } catch (cause) {
            failure = message(cause);
          }
          if (!alive.current) return;
          setErrors((current) => {
            const next = { ...current };
            if (failure) next[id] = failure;
            else delete next[id];
            return next;
          });
        }),
      );
      await reload();
      if (alive.current)
        setRefreshing((current) =>
          current.filter((id) => !targets.includes(id)),
        );
    },
    [ids, refreshSite, reload],
  );

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  // Runs once per organisation set: an added organisation gets its first refresh, and
  // a failed first load is tried again when the set changes or the user refreshes.
  useEffect(() => {
    if (initialized.current === ids) return;
    initialized.current = ids;
    const initial = reload();
    const request = generation.current;
    void initial.then((loaded) => {
      // A newer load also supersedes this response's background refresh decision.
      if (
        !alive.current ||
        initialized.current !== ids ||
        generation.current !== request
      )
        return;
      if (!loaded) {
        initialized.current = null;
        return;
      }
      const stale = staleSites(
        ids.split("\n").filter(Boolean),
        loaded.refreshed,
        Math.floor(Date.now() / 1000),
      );
      if (stale.length > 0) void refresh(stale);
    });
  }, [ids, refresh, reload]);

  return {
    items: listing?.items ?? [],
    refreshed: listing?.refreshed ?? [],
    loaded: listing !== null,
    refreshing,
    errors,
    loadError,
    reload,
    refresh,
  };
}

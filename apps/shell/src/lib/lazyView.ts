import { lazy, type ComponentType } from "react";

/**
 * A view loaded on first use, from its own chunk, so the shell parses less at launch.
 * `preload` fetches the chunk ahead of time; calling it again is free.
 */
export function lazyView<P extends object>(
  load: () => Promise<ComponentType<P>>,
) {
  let pending: Promise<{ default: ComponentType<P> }> | null = null;
  const preload = () =>
    (pending ??= load().then((component) => ({ default: component })));
  return { View: lazy(preload), preload };
}

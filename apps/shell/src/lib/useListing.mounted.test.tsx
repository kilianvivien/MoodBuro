// @vitest-environment jsdom
import { act, useLayoutEffect } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";
import type { Listing, Site } from "../ipc";
import { useListing } from "./useListing";

const site = (id: string): Site => ({
  id,
  name: id,
  wwwroot: "https://example.org",
  userId: 1,
  fullName: "Test",
});
const listing = (item: string, ...ids: string[]): Listing<string> => ({
  items: [item],
  refreshed: ids.map((siteId) => ({
    siteId,
    refreshedAt: Math.floor(Date.now() / 1000),
  })),
});

function harness() {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  const root = createRoot(document.createElement("div"));
  const load = vi.fn<() => Promise<Listing<string>>>();
  const refresh = vi
    .fn<(id: string) => Promise<void>>()
    .mockResolvedValue(undefined);
  const state = {} as ReturnType<typeof useListing<string>>;
  function Probe({ sites }: { sites: Site[] }) {
    const current = useListing(sites, load, refresh);
    useLayoutEffect(() => {
      Object.assign(state, current);
    });
    return null;
  }

  const render = (...ids: string[]) =>
    act(async () => root.render(<Probe sites={ids.map(site)} />));
  return { state, load, refresh, render, root };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

it("retries a rejected first load and refreshes only the newly added organisation", async () => {
  const { state, load, refresh, render, root } = harness();
  load
    .mockRejectedValueOnce("Unavailable")
    .mockResolvedValue(listing("cached", "a"));
  await render("a");
  expect(state.loadError).toBeTruthy();
  await act(async () => state.refresh());
  expect(state.items).toEqual(["cached"]);
  expect(state.loadError).toBeNull();
  refresh.mockClear();
  load
    .mockResolvedValueOnce(listing("cached", "a"))
    .mockResolvedValue(listing("updated", "a", "b"));
  await render("a", "b");
  expect(refresh.mock.calls).toEqual([["b"]]);
  expect(state.items).toEqual(["updated"]);
  await act(async () => root.unmount());
});

it("ignores a late initial response, including its stale refresh decision", async () => {
  const { state, load, refresh, render, root } = harness();
  let resolve!: (value: Listing<string>) => void;
  load
    .mockReturnValueOnce(
      new Promise((done) => {
        resolve = done;
      }),
    )
    .mockResolvedValue(listing("new", "a"));
  await render("a");
  await act(async () => {
    await state.reload();
  });
  await act(async () => resolve(listing("old")));
  expect(state.items).toEqual(["new"]);
  expect(refresh).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

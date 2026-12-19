import { describe, expect, it } from "vitest";
import { STALE_SECONDS, staleSites } from "./useListing";

describe("stale organisations in a cached listing", () => {
  const now = 100_000;
  it("refreshes organisations never refreshed or older than the limit", () => {
    expect(
      staleSites(
        ["fresh", "old", "new"],
        [
          { siteId: "fresh", refreshedAt: now - STALE_SECONDS },
          { siteId: "old", refreshedAt: now - STALE_SECONDS - 1 },
        ],
        now,
      ),
    ).toEqual(["old", "new"]);
  });
  it("ignores refresh times of organisations no longer listed", () => {
    expect(
      staleSites(["kept"], [{ siteId: "removed", refreshedAt: 0 }], now),
    ).toEqual(["kept"]);
    expect(staleSites([], [], now)).toEqual([]);
  });
});

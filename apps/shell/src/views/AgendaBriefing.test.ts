import { describe, expect, it } from "vitest";
import type { AgendaEvent } from "../ipc";
import type { SiteSession } from "../lib/timetable-upcoming";
import { briefingDays } from "./AgendaBriefing";

const seconds = (value: string) => Date.parse(value) / 1000;
const day = "2026-03-29";
const session = (uid: string, start: string, end: string): SiteSession => ({
  siteId: "insp",
  userId: 7,
  weekKey: "week",
  uid,
  title: uid,
  module: null,
  date: day,
  lastDate: day,
  allDay: false,
  tentative: false,
  remote: false,
  startAt: seconds(start),
  endAt: seconds(end),
  locationNote: null,
});
const deadline: AgendaEvent = {
  siteId: "insp",
  id: 21,
  name: "Submit work",
  timeStart: seconds("2026-03-29T01:30:00Z"),
  kind: "due",
  duration: 0,
  courseId: null,
  courseName: null,
};

describe("seven-day briefing", () => {
  it("uses seven Paris days across a daylight-saving transition", () => {
    const days = briefingDays(day, [], []);
    expect(days).toHaveLength(7);
    expect(days[0].end - days[0].start).toBe(23 * 3600);
    expect(days[1].end - days[1].start).toBe(24 * 3600);
    expect(days[6].day).toBe("2026-04-04");
    expect(days.every(({ items }) => items.length === 0)).toBe(true);
  });

  it("marks real overlaps and treats tentative intervals as possible conflicts", () => {
    const first = session("first", "2026-03-29T01:00Z", "2026-03-29T02:00Z");
    const adjacent = session(
      "adjacent",
      "2026-03-29T02:00Z",
      "2026-03-29T03:00Z",
    );
    const tentative = {
      ...session("tentative", "2026-03-29T01:15Z", "2026-03-29T01:45Z"),
      tentative: true,
    };
    const [result] = briefingDays(
      day,
      [deadline],
      [first, adjacent, tentative],
    );
    expect(result.items.map((item) => result.conflicts.get(item))).toEqual([
      true,
      true,
      undefined,
      undefined,
    ]);
    const [withInterval] = briefingDays(
      day,
      [{ ...deadline, duration: 600 }],
      [first, adjacent, tentative],
    );
    expect(
      withInterval.items.map((item) => withInterval.conflicts.get(item)),
    ).toEqual([false, true, false, undefined]);
  });

  it("keeps cross-midnight sessions and ignores untimed sessions for conflicts", () => {
    const spanning = session(
      "overnight",
      "2026-03-29T21:30Z",
      "2026-03-29T22:30Z",
    );
    const allDay = { ...spanning, uid: "all-day", allDay: true };
    const days = briefingDays(day, [], [allDay, spanning]);
    expect(days.map(({ items }) => items.length)).toEqual([
      2, 1, 0, 0, 0, 0, 0,
    ]);
    expect(days[0].conflicts.size).toBe(0);
    expect(days[1].items[0]).toMatchObject({
      session: { uid: "overnight", weekKey: "week" },
    });
  });
});

import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { ReactNode } from "react";
import { I18nProvider } from "../i18n/context";
import type { Locale } from "../i18n/locale";
import type { UpcomingSession } from "../lib/timetable";
import { NextSessionCards, panelPlacement } from "./NextSession";

const inLocale = (locale: Locale, node: ReactNode) =>
  renderToStaticMarkup(<I18nProvider locale={locale}>{node}</I18nProvider>);

// 17:00 in Paris on Tuesday 1 December 2026.
const now = new Date(Date.parse("2026-12-01T16:00:00Z"));
const utc = (iso: string) => Date.parse(iso) / 1000;
const base: UpcomingSession = {
  weekKey: "w49",
  uid: "lecture",
  title: "Guest lecture on public leadership",
  module: null,
  location: "Auditorium A",
  locationNote: null,
  date: "2026-12-01",
  lastDate: "2026-12-01",
  start: "16:45",
  end: "18:45",
  startAt: utc("2026-12-01T15:45:00Z"),
  endAt: utc("2026-12-01T17:45:00Z"),
  allDay: false,
  tentative: false,
  remote: false,
};
const seminar = {
  ...base,
  uid: "seminar",
  title: "Management seminar",
  location: "Room 4",
  date: "2026-12-02",
  lastDate: "2026-12-02",
  start: "10:00",
  end: "12:00",
  startAt: utc("2026-12-02T09:00:00Z"),
  endAt: utc("2026-12-02T11:00:00Z"),
};
const workshop = {
  ...seminar,
  uid: "workshop",
  title: "Workshops",
  location: null,
  start: "13:30",
  end: "16:30",
  startAt: utc("2026-12-02T12:30:00Z"),
  endAt: utc("2026-12-02T15:30:00Z"),
  tentative: true,
};
const sports = {
  ...base,
  uid: "sports",
  title: "Sports day",
  location: null,
  date: "2026-12-03",
  lastDate: "2026-12-03",
  start: null,
  end: null,
  startAt: null,
  endAt: null,
  allDay: true,
  remote: true,
};

const cards = (
  locale: Locale,
  sessions: readonly UpcomingSession[],
  hasSavedWeek = true,
) =>
  inLocale(
    locale,
    <NextSessionCards
      sessions={sessions}
      now={now}
      hasSavedWeek={hasSavedWeek}
      onShow={vi.fn()}
    />,
  );

describe("Upcoming sessions panel", () => {
  it("leads with the session in progress, then groups the rest by day", () => {
    const html = cards("fr", [base, seminar, workshop, sports]);
    expect(html.match(/data-featured/g)).toHaveLength(1);
    expect(html).toMatch(/data-current="true">En cours</);
    // The featured card says when, what and where.
    expect(html).toContain("16:45–18:45");
    expect(html).toContain("Aujourd’hui");
    expect(html).toContain("Guest lecture on public leadership");
    expect(html).toContain("Auditorium A");
    // En cours, then one heading per later day; each card has its own times.
    expect(html.match(/class="session-heading"/g)).toHaveLength(3);
    expect(html).toContain(">Demain</h3>");
    expect(html).toContain('<span class="session-card-start">13:30</span>');
    expect(html).toContain('<span class="session-card-end">16:30</span>');
    expect(html).toContain("Journée");
    expect(html).toContain("À distance");
    expect(html).toContain('data-tentative="true"');
    expect(html).toContain("Provisoire");
    // Seminar before workshop, both before the next day.
    expect(html.indexOf("Management seminar")).toBeLessThan(
      html.indexOf("Workshops"),
    );
    expect(html.indexOf("Workshops")).toBeLessThan(html.indexOf("Sports day"));
    expect(html).toContain("Afficher l’emploi du temps");
  });

  it("names each card in full for VoiceOver and the tooltip", () => {
    const html = cards("en", [seminar, workshop]);
    expect(html).toContain(">Next</h3>");
    expect(html).not.toContain("data-current");
    expect(html).toContain("Management seminar · Room 4");
    expect(html).toContain("13:30–16:30 · Workshops · Tentative");
    expect(html).toContain("Show Timetable");
  });

  it("keeps all-day and timed cards for the same day together", () => {
    const later = {
      ...seminar,
      uid: "later",
      title: "Later session",
      date: sports.date,
      lastDate: sports.date,
      startAt: utc("2026-12-03T09:00:00Z"),
      endAt: utc("2026-12-03T11:00:00Z"),
    };
    const allDay = { ...sports, date: seminar.date, lastDate: seminar.date };
    const html = cards("fr", [base, seminar, later, allDay]);
    expect(html.match(/>Demain<\/h3>/g)).toHaveLength(1);
    expect(html.indexOf("Sports day")).toBeLessThan(
      html.indexOf("Later session"),
    );
  });

  it("says why the panel is empty and still offers the timetable", () => {
    expect(cards("en", [], false)).toContain("No saved timetable week");
    const none = cards("fr", []);
    expect(none).toContain("Aucune séance dans les 7 prochains jours");
    expect(none).toContain("Afficher l’emploi du temps");
    expect(none).not.toContain("session-card");
  });
});

describe("panelPlacement", () => {
  it("opens directly under the trigger, right edges aligned", () => {
    expect(
      panelPlacement({ left: 900, right: 1140, bottom: 40 }, 1200),
    ).toEqual({ top: 46, left: 800 });
  });
  it("aligns left edges when the trigger is near the leading edge", () => {
    expect(panelPlacement({ left: 120, right: 200, bottom: 40 }, 1200)).toEqual(
      { top: 46, left: 120 },
    );
  });
  it("stays inside the window", () => {
    // The trigger runs past the right margin: clamp, never overflow.
    expect(
      panelPlacement({ left: 1000, right: 1198, bottom: 40 }, 1200).left,
    ).toBe(1200 - 12 - 340);
    expect(panelPlacement({ left: 4, right: 30, bottom: 40 }, 1200).left).toBe(
      12,
    );
    // Narrow window: the panel shrinks to the margins.
    expect(
      panelPlacement({ left: 200, right: 290, bottom: 40 }, 300).left,
    ).toBe(12);
  });
});

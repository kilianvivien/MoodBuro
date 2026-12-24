// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../../i18n/context";
import type { Questions, Session, TimetableChoices } from "../../lib/timetable";
import { SessionDetails } from "./SessionDetails";
import { WeekCalendar, WeekList } from "./WeekCalendar";

const unread: Session = {
  uid: "unread",
  title: "Atelier",
  module: null,
  location: null,
  locationNote: null,
  speakers: [],
  cohortLabel: null,
  preparation: null,
  notes: [],
  remote: false,
  date: "2027-01-11",
  lastDate: "2027-01-11",
  start: null,
  end: null,
  startAt: null,
  endAt: null,
  allDay: true,
  tentative: true,
  links: [],
  cancelled: false,
  doubt: {
    day: false,
    hours: true,
    label: null,
    printedRow: "9hOO · Atelier",
  },
};
const choices: TimetableChoices = {
  groups: {},
  halfPromotion: {},
  rooms: {},
  times: {},
  sport: {},
};
const questions: Questions = {
  groups: [],
  participation: [],
  halfPromotion: [],
  times: [
    {
      uid: "unread",
      title: "Atelier",
      date: "2027-01-11",
      start: null,
      end: null,
      location: null,
      cohortLabel: null,
      module: null,
    },
  ],
  sport: [],
  lv1: [],
  lv1Rooms: [],
};

let host: HTMLElement;
let root: Root;
beforeEach(() => {
  (globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true;
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
});
const show = (node: React.ReactNode) =>
  act(() => root.render(<I18nProvider locale="en">{node}</I18nProvider>));
const details = (session: Session, onChoices = vi.fn(), editable = true) =>
  show(
    <SessionDetails
      session={session}
      question={null}
      questions={editable ? questions : null}
      choices={choices}
      editable={editable}
      busy={false}
      onChoices={onChoices}
      onClose={() => {}}
    />,
  );
const type = (index: number, value: string) =>
  act(() => {
    const input =
      host.querySelectorAll<HTMLInputElement>('input[type="time"]')[index];
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });

describe("sessions the PDF reader was unsure of", () => {
  it("never shows unread hours as a whole day", () => {
    const calendar = { pending: new Set<string>(), selected: null };
    show(
      <>
        <WeekCalendar
          monday="2027-01-11"
          today="2027-01-01"
          sessions={[unread]}
          onSelect={() => {}}
          {...calendar}
        />
        <WeekList sessions={[unread]} onSelect={() => {}} {...calendar} />
      </>,
    );
    const card = host.querySelector(".week-session")!;
    expect(card.textContent).toContain("Time unset");
    expect(card.getAttribute("aria-label")).toContain("To check");
    expect(card.getAttribute("aria-label")).not.toContain("All day");
    expect(host.querySelector(".event-time")!.textContent).toBe("Time unset");
  });

  it("shows the printed row, and says where to fill the hours only when it can be done", () => {
    details(unread);
    expect(host.textContent).toContain("In the PDF: 9hOO · Atelier");
    expect(host.textContent).toContain("Fill them in below");
    details(unread, vi.fn(), false);
    expect(host.textContent).toContain("The hours could not be read.");
    expect(host.textContent).not.toContain("Fill them in below");
    details({ ...unread, doubt: undefined });
    expect(host.querySelector(".session-doubt")).toBeNull();
  });

  it("keeps the first time typed until the second completes it", () => {
    const onChoices = vi.fn();
    details(unread, onChoices);
    type(0, "09:00");
    expect(onChoices).not.toHaveBeenCalled();
    type(1, "08:00");
    expect(onChoices).not.toHaveBeenCalled();
    expect(host.textContent).toContain("The end must be after the start.");
    type(1, "10:30");
    expect(onChoices).toHaveBeenCalledExactlyOnceWith({
      ...choices,
      times: { unread: { start: "09:00", end: "10:30" } },
    });
  });
});

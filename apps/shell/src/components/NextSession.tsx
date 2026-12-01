import {
  CalendarClock,
  CalendarDays,
  ChevronDown,
  MapPin,
  Video,
} from "lucide-react";
import {
  useEffect,
  useEffectEvent,
  useId,
  useRef,
  type KeyboardEvent,
  type ToggleEvent,
} from "react";
import { useI18n } from "../i18n/context";
import type { Messages } from "../i18n/messages";
import type { Site } from "../ipc";
import type { UpcomingSession } from "../lib/timetable";
import {
  addIsoDays,
  nextSessions,
  parisToday,
  TOOLBAR_DAYS,
  useUpcomingSessions,
} from "../lib/timetable-upcoming";
import type { TimetableTarget } from "../views/Timetable";

/** Matches `.next-session-preview` `width` and its 12 pt window margin. */
const PANEL_WIDTH = 340;
const PANEL_MARGIN = 12;
const PANEL_GAP = 6;

/**
 * Where the panel opens: directly under its trigger, right edges aligned (the
 * trigger sits at the trailing end of the toolbar), and moved only as far as
 * the window edges require.
 */
export function panelPlacement(
  trigger: { left: number; right: number; bottom: number },
  viewport: number,
) {
  const width = Math.min(PANEL_WIDTH, viewport - PANEL_MARGIN * 2);
  const max = Math.max(PANEL_MARGIN, viewport - PANEL_MARGIN - width);
  // A trigger too close to the leading edge aligns left edges instead.
  const preferred =
    trigger.right - width >= PANEL_MARGIN
      ? trigger.right - width
      : trigger.left;
  return {
    top: Math.round(trigger.bottom + PANEL_GAP),
    left: Math.round(Math.min(max, Math.max(PANEL_MARGIN, preferred))),
  };
}

type Formatters = {
  t: Messages;
  weekday: (value: string) => string;
  relativeDay: (value: string) => string;
  fullDay: (value: string) => string;
  time: (session: UpcomingSession) => string;
};

function useFormatters(today: string): Formatters {
  const { t, date } = useI18n();
  const weekday = (value: string) =>
    date(new Date(`${value}T00:00:00Z`), { weekday: "short", timeZone: "UTC" });
  const fullDay = (value: string) =>
    date(new Date(`${value}T00:00:00Z`), {
      weekday: "short",
      day: "numeric",
      month: "short",
      timeZone: "UTC",
    });
  const relativeDay = (value: string) =>
    value <= today
      ? t.timetable.today
      : value === addIsoDays(today, 1)
        ? t.nextSession.tomorrow
        : fullDay(value);
  const time = (session: UpcomingSession) =>
    session.start
      ? session.end
        ? `${session.start}–${session.end}`
        : session.start
      : session.allDay
        ? t.timetable.allDay
        : t.agenda.timeUnknown;
  return { t, weekday, relativeDay, fullDay, time };
}

function isCurrent(session: UpcomingSession, now: Date, today: string) {
  const seconds = Math.floor(now.getTime() / 1000);
  return session.allDay
    ? session.date <= today
    : session.startAt !== null &&
        session.startAt <= seconds &&
        session.endAt !== null &&
        session.endAt > seconds;
}

function details(session: UpcomingSession, f: Formatters) {
  return [
    f.fullDay(session.date),
    f.time(session),
    session.title,
    session.location,
    session.remote && f.t.timetable.session.remote,
    session.tentative && f.t.timetable.tentative,
  ]
    .filter(Boolean)
    .join(" · ");
}

function target(session: UpcomingSession): TimetableTarget {
  return {
    show: { date: session.date, uid: session.uid, weekKey: session.weekKey },
  };
}

/** Room, Remote and Tentative: the same facts, in the same order, on every card. */
function Facts({ session, t }: { session: UpcomingSession; t: Messages }) {
  if (!session.location && !session.remote && !session.tentative) return null;
  return (
    <span className="session-card-facts">
      {session.location && (
        <span className="session-card-place">
          <MapPin size={12} strokeWidth={2} aria-hidden="true" />
          <span>{session.location}</span>
        </span>
      )}
      {session.remote && (
        <span className="session-card-place">
          <Video size={12} strokeWidth={2} aria-hidden="true" />
          <span>{t.timetable.session.remote}</span>
        </span>
      )}
      {session.tentative && (
        <span className="tag session-card-tag">{t.timetable.tentative}</span>
      )}
    </span>
  );
}

/**
 * The panel's content: the current or next session as a large card, then the
 * rest grouped by day as compact cards, then Show Timetable. Every card opens
 * Agenda › Timetable with that session selected.
 */
export function NextSessionCards({
  sessions,
  now,
  hasSavedWeek,
  onShow,
}: {
  sessions: readonly UpcomingSession[];
  now: Date;
  hasSavedWeek: boolean;
  onShow: (target: TimetableTarget) => void;
}) {
  const today = parisToday(now);
  const f = useFormatters(today);
  const { t } = f;
  const [first, ...later] = sessions;
  const current = first && isCurrent(first, now, today);
  const days = new Map<string, UpcomingSession[]>();
  for (const session of later) {
    const day = session.date < today ? today : session.date;
    const group = days.get(day);
    if (group) group.push(session);
    else days.set(day, [session]);
  }
  const groups = [...days].sort(([firstDay], [secondDay]) =>
    firstDay.localeCompare(secondDay),
  );
  return (
    <>
      {first ? (
        <section
          className="session-section"
          aria-label={current ? t.nextSession.current : t.nextSession.next}
        >
          <h3 className="session-heading" data-current={current || undefined}>
            {current ? t.nextSession.current : t.nextSession.next}
          </h3>
          <button
            type="button"
            className="session-card"
            data-featured
            data-tentative={first.tentative || undefined}
            title={details(first, f)}
            aria-label={details(first, f)}
            onClick={() => onShow(target(first))}
          >
            <span className="session-card-when">
              <span className="session-card-time">{f.time(first)}</span>
              <span className="session-card-day">
                {f.relativeDay(first.date)}
              </span>
            </span>
            <span className="session-card-title">{first.title}</span>
            <Facts session={first} t={t} />
          </button>
        </section>
      ) : (
        <p className="session-empty">
          {hasSavedWeek ? t.nextSession.none : t.nextSession.noWeek}
        </p>
      )}
      {groups.map(([day, sessions]) => (
        <section
          key={day}
          className="session-section"
          aria-label={f.relativeDay(day)}
        >
          <h3 className="session-heading">{f.relativeDay(day)}</h3>
          <ul className="session-list" role="list">
            {sessions.map((session) => (
              <li key={session.uid}>
                <button
                  type="button"
                  className="session-card"
                  data-tentative={session.tentative || undefined}
                  title={details(session, f)}
                  aria-label={details(session, f)}
                  onClick={() => onShow(target(session))}
                >
                  <span className="session-card-clock">
                    {session.start ? (
                      <>
                        <span className="session-card-start">
                          {session.start}
                        </span>
                        {session.end && (
                          <span className="session-card-end">
                            {session.end}
                          </span>
                        )}
                      </>
                    ) : (
                      <span className="session-card-start">
                        {session.allDay
                          ? t.timetable.allDayShort
                          : t.agenda.timeUnknown}
                      </span>
                    )}
                  </span>
                  <span className="session-card-body">
                    <span className="session-card-title">{session.title}</span>
                    <Facts session={session} t={t} />
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      <button
        type="button"
        className="session-show"
        onClick={() => onShow({ show: { date: today, uid: null } })}
      >
        <CalendarDays size={14} strokeWidth={1.75} aria-hidden="true" />
        <span>{t.nextSession.show}</span>
      </button>
    </>
  );
}

/** Up/Down/Home/End move between the panel's buttons, as in a menu. */
function moveFocus(event: KeyboardEvent<HTMLElement>) {
  const keys = ["ArrowDown", "ArrowUp", "Home", "End"];
  if (!keys.includes(event.key)) return;
  const items = [
    ...event.currentTarget.querySelectorAll<HTMLButtonElement>("button"),
  ];
  if (items.length === 0) return;
  event.preventDefault();
  const at = items.indexOf(document.activeElement as HTMLButtonElement);
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? items.length - 1
        : event.key === "ArrowDown"
          ? at < 0
            ? 0
            : Math.min(items.length - 1, at + 1)
          : Math.max(0, at - 1);
  items[next]?.focus();
}

export function NextSession({
  site,
  paused,
  onShow,
  onOpenChange,
}: {
  site: Site;
  paused: boolean;
  onShow: (target: TimetableTarget) => void;
  /** Resolve once the shell has changed its stacking order. */
  onOpenChange: (open: boolean) => Promise<boolean>;
}) {
  const popover = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const open = useRef(false);
  const pendingLayer = useRef<Promise<boolean> | null>(null);
  const { reads, sessions, now } = useUpcomingSessions(
    [site],
    TOOLBAR_DAYS + 1,
  );
  const result = reads[0]?.result;
  const today = parisToday(now);
  const f = useFormatters(today);
  const { t } = f;
  const report = useEffectEvent((value: boolean) => {
    if (open.current === value) return;
    open.current = value;
    const element = panel.current;
    const request = onOpenChange(value);
    pendingLayer.current = value ? request : null;
    if (!value) {
      element?.removeAttribute("data-layer-ready");
      return;
    }
    // Let the entrance animation start once AppKit has brought the shell forward.
    void request.then((ready) => {
      if (
        pendingLayer.current !== request ||
        !element?.matches(":popover-open")
      )
        return;
      if (!ready) {
        element.hidePopover();
        return;
      }
      element.setAttribute("data-layer-ready", "");
      element.querySelector<HTMLButtonElement>("button")?.focus();
    });
  });
  // Quick Open (or anything else that pauses the toolbar) takes over.
  useEffect(() => {
    if (!result) report(false);
    else if (paused) panel.current?.hidePopover?.();
  }, [paused, result]);
  // Leaving the site view unmounts the panel without a toggle event.
  useEffect(() => () => report(false), []);
  // As a menu would, the panel closes when the window is resized.
  useEffect(() => {
    const close = () => panel.current?.hidePopover?.();
    window.addEventListener("resize", close);
    return () => window.removeEventListener("resize", close);
  }, []);

  if (!result) return null;
  const list = nextSessions(sessions, now);
  const first = list[0];
  const current = first && isCurrent(first, now, today);
  const empty = result.hasSavedWeek ? t.nextSession.none : t.nextSession.noWeek;
  const when =
    first &&
    (current
      ? t.nextSession.current
      : [
          first.date !== today && f.weekday(first.date),
          first.start ?? f.time(first),
        ]
          .filter(Boolean)
          .join(" "));
  const description = t.nextSession.label(
    first
      ? `${current ? t.nextSession.current + " · " : ""}${details(first, f)}`
      : empty,
  );

  function place(event: ToggleEvent<HTMLDivElement>) {
    const element = panel.current;
    const rect = trigger.current?.getBoundingClientRect();
    if (event.newState !== "open" || !element || !rect) return;
    const { top, left } = panelPlacement(rect, window.innerWidth);
    element.style.top = `${top}px`;
    element.style.left = `${left}px`;
  }
  function toggled(event: ToggleEvent<HTMLDivElement>) {
    report(event.newState === "open");
  }

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="tool next-session"
        title={description}
        aria-label={description}
        aria-haspopup="dialog"
        disabled={paused}
        popoverTarget={popover}
      >
        <CalendarClock size={16} strokeWidth={1.75} aria-hidden="true" />
        {first && (
          <>
            <span className="next-session-when">{when}</span>
            <span className="next-session-title">{first.title}</span>
          </>
        )}
        <ChevronDown size={12} strokeWidth={2} aria-hidden="true" />
      </button>
      <div
        ref={panel}
        id={popover}
        className="next-session-preview"
        popover="auto"
        role="dialog"
        aria-label={t.nextSession.menu}
        onBeforeToggle={place}
        onToggle={toggled}
        onKeyDown={moveFocus}
      >
        <NextSessionCards
          sessions={list}
          now={now}
          hasSavedWeek={result.hasSavedWeek}
          onShow={(target) => {
            panel.current?.hidePopover?.();
            onShow(target);
          }}
        />
      </div>
    </>
  );
}

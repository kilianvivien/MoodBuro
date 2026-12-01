import { CalendarClock, ChevronDown } from "lucide-react";
import { Fragment, useId } from "react";
import { useI18n } from "../i18n/context";
import { desktop, type Site } from "../ipc";
import { timetable } from "../lib/timetable";
import {
  addIsoDays,
  nextSessions,
  parisToday,
  TOOLBAR_DAYS,
  useUpcomingSessions,
} from "../lib/timetable-upcoming";
import type { TimetableTarget } from "../views/Timetable";

export function NextSession({
  site,
  paused,
  onShow,
  onError,
}: {
  site: Site;
  paused: boolean;
  onShow: (target: TimetableTarget) => void;
  onError: (cause: unknown) => void;
}) {
  const { t, date } = useI18n();
  const popover = useId();
  const { reads, sessions, now } = useUpcomingSessions(
    [site],
    TOOLBAR_DAYS + 1,
  );
  const result = reads[0]?.result;
  if (!result) return null;
  const list = nextSessions(sessions, now);
  const first = list[0];
  const today = parisToday(now);
  const day = (value: string) =>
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
  const nowSeconds = Math.floor(now.getTime() / 1000);
  const current =
    first &&
    (first.allDay
      ? first.date <= today
      : first.startAt !== null &&
        first.startAt <= nowSeconds &&
        first.endAt !== null &&
        first.endAt > nowSeconds);
  const time = (session: (typeof list)[number]) =>
    session.start
      ? session.end
        ? `${session.start}–${session.end}`
        : session.start
      : session.allDay
        ? t.timetable.allDay
        : t.agenda.timeUnknown;
  const details = (session: (typeof list)[number]) =>
    [
      fullDay(session.date),
      time(session),
      session.title,
      session.location,
      session.remote && t.timetable.session.remote,
      session.tentative && t.timetable.tentative,
    ]
      .filter(Boolean)
      .join(" · ");
  const empty = result.hasSavedWeek ? t.nextSession.none : t.nextSession.noWeek;
  const when =
    first &&
    (current
      ? t.nextSession.current
      : [first.date !== today && day(first.date), first.start ?? time(first)]
          .filter(Boolean)
          .join(" "));
  const description = t.nextSession.label(
    first
      ? `${current ? t.nextSession.current + " · " : ""}${details(first)}`
      : empty,
  );
  return (
    <>
      <button
        type="button"
        className="tool next-session"
        title={description}
        aria-label={description}
        aria-haspopup={desktop ? "menu" : "dialog"}
        disabled={paused}
        popoverTarget={desktop ? undefined : popover}
        onClick={
          desktop
            ? (event) => {
                void timetable
                  .nextMenu(
                    site.id,
                    site.userId,
                    event.currentTarget.getBoundingClientRect().left,
                  )
                  .catch(onError);
              }
            : undefined
        }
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
      {!desktop && (
        <div
          id={popover}
          className="next-session-preview"
          popover="auto"
          role="dialog"
          aria-label={t.nextSession.menu}
        >
          {list.length === 0 ? (
            <p className="next-session-empty">{empty}</p>
          ) : (
            <p className="next-session-heading">
              {current ? t.nextSession.current : t.nextSession.next}
            </p>
          )}
          {list.map((session, index) => (
            <Fragment key={session.uid}>
              {index === 1 && (
                <p className="next-session-heading">{t.nextSession.later}</p>
              )}
              <button
                type="button"
                className="next-session-row"
                title={details(session)}
                aria-label={details(session)}
                data-tentative={session.tentative || undefined}
                onClick={() =>
                  onShow({
                    show: {
                      date: session.date,
                      uid: session.uid,
                      weekKey: session.weekKey,
                    },
                  })
                }
              >
                <span className="next-session-row-time">{time(session)}</span>
                <span className="next-session-row-title">{session.title}</span>
                <span className="next-session-row-day">
                  {relativeDay(session.date)}
                </span>
                <span className="next-session-row-meta">
                  {[
                    session.location,
                    session.remote && t.timetable.session.remote,
                    session.tentative && t.timetable.tentative,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </button>
            </Fragment>
          ))}
          <button
            type="button"
            className="next-session-row next-session-show"
            onClick={() => onShow({ show: { date: today, uid: null } })}
          >
            {t.nextSession.show}
          </button>
        </div>
      )}
    </>
  );
}

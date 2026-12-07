import { useI18n } from "../i18n/context";
import type { AgendaEvent, Site } from "../ipc";
import {
  addIsoDays,
  parisToday,
  type SiteSession,
  useUpcomingSessions,
} from "../lib/timetable-upcoming";
import { Notice, Skeleton } from "../components/ui";

type Item =
  | { kind: "deadline"; event: AgendaEvent; from: number; to: number | null }
  | { kind: "session"; session: SiteSession; from: number; to: number | null };

const PARIS = "Europe/Paris";

function midnight(day: string) {
  const utc = Date.parse(`${day}T00:00:00Z`) / 1000;
  // Paris midnight is UTC midnight minus one or two elapsed hours.
  return parisToday(new Date((utc - 7200) * 1000)) === day
    ? utc - 7200
    : utc - 3600;
}

export function briefingDays(
  first: string,
  events: readonly AgendaEvent[],
  sessions: readonly SiteSession[],
) {
  return Array.from({ length: 7 }, (_, index) => {
    const day = addIsoDays(first, index);
    const start = midnight(day);
    const end = midnight(addIsoDays(day, 1));
    const onDay = (from: number, to: number | null) =>
      from < end && (to === null ? from >= start : to > start);
    const items: Item[] = [];
    for (const event of events) {
      if (event.kind !== "due") continue;
      const from = event.timeStart;
      const to = event.duration > 0 ? from + event.duration : null;
      if (onDay(from, to)) items.push({ kind: "deadline", event, from, to });
    }
    for (const session of sessions) {
      if (session.allDay || session.startAt === null) {
        if (session.date <= day && day <= session.lastDate)
          items.push({ kind: "session", session, from: start, to: null });
      } else {
        const from = session.startAt;
        const to =
          session.endAt !== null && session.endAt > from ? session.endAt : null;
        if (onDay(from, to)) items.push({ kind: "session", session, from, to });
      }
    }
    items.sort((a, b) => a.from - b.from);
    const conflicts = new Map<Item, boolean>();
    for (const [index, item] of items.entries()) {
      if (item.to === null) continue;
      for (let next = index + 1; next < items.length; next++) {
        const other = items[next];
        if (other.from >= item.to) break;
        if (
          other.to === null ||
          Math.max(start, item.from, other.from) >=
            Math.min(end, item.to, other.to)
        )
          continue;
        const tentative =
          (item.kind === "session" && item.session.tentative) ||
          (other.kind === "session" && other.session.tentative);
        for (const overlapping of [item, other]) {
          if (conflicts.get(overlapping) !== false)
            conflicts.set(overlapping, tentative);
        }
      }
    }
    return { day, start, end, items, conflicts };
  });
}

export function AgendaBriefing({
  sites,
  timetableSites,
  events,
  refreshed,
  onOpenEvent,
  onShowSession,
}: {
  sites: readonly Site[];
  timetableSites: readonly Site[];
  events: readonly AgendaEvent[];
  refreshed: { siteId: string; refreshedAt: number }[];
  onOpenEvent: (event: AgendaEvent) => void;
  onShowSession?: (session: SiteSession) => void;
}) {
  const { t, date } = useI18n();
  const copy = t.agenda.briefing;
  const { now, reads, sessions } = useUpcomingSessions(timetableSites, 7);
  const bySite = new Map(sites.map((site) => [site.id, site.name]));
  const time = (seconds: number) =>
    date(new Date(seconds * 1000), {
      hour: "numeric",
      minute: "2-digit",
      timeZone: PARIS,
    });
  return (
    <>
      {/* One compact block: where times come from and how fresh each site is. */}
      <div className="section-footnote briefing-sources">
        <p>{t.agenda.timeZone(PARIS)}</p>
        {sites.map(({ id, name }) => {
          const last = refreshed.find((entry) => entry.siteId === id);
          return (
            <p key={id}>
              {last
                ? copy.checked(
                    name,
                    date(new Date(last.refreshedAt * 1000), {
                      dateStyle: "medium",
                      timeStyle: "short",
                      timeZone: PARIS,
                    }),
                  )
                : copy.noDeadlinesCache(name)}
            </p>
          );
        })}
      </div>
      {reads.some(({ result }) => result === null) && (
        <Notice tone="error">{t.agenda.sessionsFailed}</Notice>
      )}
      {timetableSites.length > reads.length && <Skeleton rows={2} />}
      {briefingDays(parisToday(now), events, sessions).map(
        ({ day, start, end, items, conflicts }) => (
          <section key={day} className="day-section briefing-day">
            <h3 className="day-title">
              <time dateTime={day}>
                {date(new Date(`${day}T12:00:00Z`), {
                  weekday: "long",
                  day: "numeric",
                  month: "short",
                  timeZone: PARIS,
                })}
              </time>
            </h3>
            {items.length > 0 && (
              <ul className="group" role="list">
                {items.map((item) => {
                  const session = item.kind === "session" ? item.session : null;
                  const event = item.kind === "deadline" ? item.event : null;
                  const title = session?.title ?? event?.name;
                  const siteId = session?.siteId ?? event?.siteId ?? "";
                  const label = session?.allDay
                    ? t.timetable.allDayShort
                    : session?.startAt === null
                      ? t.agenda.timeUnknown
                      : item.from < start
                        ? copy.ongoing
                        : time(item.from);
                  const details = [
                    session?.location ??
                      session?.locationNote ??
                      event?.courseName,
                    sites.length > 1 && bySite.get(siteId),
                    event && t.agenda.kinds.due,
                    session?.tentative && t.timetable.tentative,
                    conflicts.has(item) &&
                      (conflicts.get(item)
                        ? copy.possibleConflict
                        : copy.conflict),
                  ]
                    .filter(Boolean)
                    .join(" · ");
                  return (
                    <li
                      className="list-row briefing-row"
                      key={
                        session
                          ? `session:${siteId}:${session.uid}`
                          : `deadline:${siteId}:${event?.id}`
                      }
                    >
                      <span className="event-time">
                        {label}
                        {item.to !== null && (
                          <span>
                            {item.to >= end
                              ? copy.throughMidnight
                              : t.agenda.until(time(item.to))}
                          </span>
                        )}
                      </span>
                      <span className="row-text">
                        <span className="row-title">{title}</span>
                        {details && (
                          <span className="row-subtitle">{details}</span>
                        )}
                      </span>
                      {session && onShowSession && (
                        <button
                          className="button small"
                          aria-label={t.agenda.showSession(session.title)}
                          onClick={() => onShowSession(session)}
                        >
                          {t.agenda.show}
                        </button>
                      )}
                      {event && (
                        <button
                          className="button small"
                          aria-label={t.agenda.openLabel(event.name)}
                          onClick={() => onOpenEvent(event)}
                        >
                          {t.agenda.open}
                        </button>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
            {items.length === 0 && reads.length === 0 && (
              <p className="section-footnote">{copy.noItems}</p>
            )}
            {reads.map(({ account, result }) => {
              if (!result) return null;
              const name = bySite.get(account.id) ?? "";
              const covered = result.coverage.some(
                ([from, to]) => from <= day && day <= to,
              );
              const hasClass = items.some(
                (item) =>
                  item.kind === "session" && item.session.siteId === account.id,
              );
              if (covered && hasClass) return null;
              return (
                <p className="section-footnote" key={account.id}>
                  {covered ? copy.noClasses(name) : copy.noCoverage(name)}
                </p>
              );
            })}
          </section>
        ),
      )}
    </>
  );
}

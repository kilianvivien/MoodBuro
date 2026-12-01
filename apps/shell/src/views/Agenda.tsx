import { CalendarSubscription } from "../components/CalendarSubscription";
import {
  Bell,
  BellRing,
  CalendarDays,
  CalendarRange,
  CircleAlert,
  Share,
} from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import {
  desktop,
  ipc,
  message,
  type AgendaEvent,
  type ReminderPick,
  type Site,
} from "../ipc";
import { useI18n } from "../i18n/context";
import { ErrorText } from "../i18n/ErrorText";
import { dayLabel, groupByDay, timeLabel, timeZone } from "../lib/time";
import { useListing } from "../lib/useListing";
import {
  agendaEntries,
  useUpcomingSessions,
  type SiteSession,
} from "../lib/timetable-upcoming";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import {
  EmptyState,
  Notice,
  PageHeader,
  RefreshControl,
  Segmented,
  SiteSelect,
  Skeleton,
} from "../components/ui";
import { AgendaBriefing } from "./AgendaBriefing";
import { Timetable, type TimetableRequest } from "./Timetable";

const VIEW_KEY = "moodburo.agenda.view";
type AgendaMode = "list" | "week" | "briefing";
function savedAgendaView(): AgendaMode {
  try {
    const saved = localStorage.getItem(VIEW_KEY);
    return saved === "week" || saved === "briefing" ? saved : "list";
  } catch {
    return "list";
  }
}

export function AgendaList({
  events,
  sessions = [],
  range = { start: null, end: null },
  hasTimetable = false,
  sites,
  now = new Date(),
  picks = [],
  onRemind,
  onOpen,
  onShowSession,
}: {
  events: readonly AgendaEvent[];
  sessions?: readonly SiteSession[];
  range?: { start: number | null; end: number | null };
  hasTimetable?: boolean;
  sites: readonly Site[];
  now?: Date;
  /** One-off reminders already set on single deadlines. */
  picks?: readonly ReminderPick[];
  onRemind?: (
    event: AgendaEvent,
    offset: ReminderPick["offset"],
    on: boolean,
  ) => void;
  onOpen: (event: AgendaEvent) => void;
  onShowSession?: (session: SiteSession) => void;
}) {
  const { t, locale } = useI18n();
  const entries = agendaEntries(events, sessions, now, range, locale);
  if (entries.length === 0)
    return (
      <EmptyState
        icon={<CalendarDays size={22} strokeWidth={1.75} />}
        title={t.agenda.empty}
        hint={hasTimetable ? t.agenda.emptyHintTimetable : t.agenda.emptyHint}
      />
    );
  return groupByDay(entries, (entry) => entry.at, now).map((group) => (
    <section key={group.offset} className="day-section">
      <h3 className="day-title">{dayLabel(locale, group.date, now)}</h3>
      <ul className="group" role="list">
        {group.items.map((entry) => {
          if (entry.kind === "session")
            return (
              <SessionRow
                key={`session:${entry.session.siteId}:${entry.session.uid}`}
                session={entry.session}
                siteName={
                  sites.length > 1
                    ? sites.find((site) => site.id === entry.session.siteId)
                        ?.name
                    : undefined
                }
                onShow={onShowSession}
              />
            );
          const event = entry.event;
          const start = new Date(event.timeStart * 1000);
          const end = new Date((event.timeStart + event.duration) * 1000);
          const where = [
            event.courseName,
            sites.length > 1 &&
              sites.find((site) => site.id === event.siteId)?.name,
          ]
            .filter(Boolean)
            .join(" · ");
          const pick = picks.find(
            (p) => p.siteId === event.siteId && p.eventId === event.id,
          );
          // The latest reminder still ahead: a day before, else an hour before.
          const ahead = ([86400, 3600] as const).find(
            (offset) => event.timeStart - offset > now.getTime() / 1000 + 60,
          );
          const offset = pick?.offset ?? ahead;
          const remind =
            onRemind && event.kind === "due" && offset
              ? t.agenda.remind[
                  pick
                    ? offset === 3600
                      ? "onHour"
                      : "onDay"
                    : offset === 3600
                      ? "hour"
                      : "day"
                ](event.name)
              : null;
          return (
            <li className="list-row" key={`${event.siteId}:${event.id}`}>
              <time className="event-time" dateTime={start.toISOString()}>
                {timeLabel(locale, start)}
                {event.duration > 0 && (
                  <span>{t.agenda.until(timeLabel(locale, end))}</span>
                )}
              </time>
              <span className="row-text">
                <span className="row-title" title={event.name}>
                  {event.name}
                </span>
                {where && <span className="row-subtitle">{where}</span>}
              </span>
              <span className="tag" data-kind={event.kind}>
                {t.agenda.kinds[event.kind] ?? t.agenda.kinds.other}
              </span>
              {remind && offset && (
                <button
                  className="button icon small remind-toggle"
                  title={remind}
                  aria-label={remind}
                  aria-pressed={Boolean(pick)}
                  onClick={() => onRemind?.(event, offset, !pick)}
                >
                  {pick ? (
                    <BellRing size={13} strokeWidth={2} aria-hidden="true" />
                  ) : (
                    <Bell size={13} strokeWidth={2} aria-hidden="true" />
                  )}
                </button>
              )}
              <button
                className="button small"
                aria-label={t.agenda.openLabel(event.name)}
                onClick={() => onOpen(event)}
              >
                {t.agenda.open}
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  ));
}

function SessionRow({
  session,
  siteName,
  onShow,
}: {
  session: SiteSession;
  siteName?: string;
  onShow?: (session: SiteSession) => void;
}) {
  const { t, locale, date } = useI18n();
  const start =
    session.startAt === null || session.allDay
      ? null
      : new Date(session.startAt * 1000);
  const end =
    start && session.endAt !== null ? new Date(session.endAt * 1000) : null;
  const through =
    session.lastDate !== session.date &&
    t.agenda.untilDay(
      date(new Date(`${session.lastDate}T00:00:00Z`), {
        day: "numeric",
        month: "short",
        timeZone: "UTC",
      }),
    );
  const details =
    [
      through,
      session.location ?? session.locationNote,
      session.module,
      session.remote && t.timetable.session.remote,
      siteName,
      session.tentative && t.timetable.tentative,
    ]
      .filter(Boolean)
      .join(" · ") || t.timetable.tab;
  return (
    <li
      className="list-row agenda-session"
      data-tentative={session.tentative || undefined}
    >
      <time
        className="event-time"
        dateTime={start?.toISOString() ?? session.date}
      >
        {start
          ? timeLabel(locale, start)
          : session.allDay
            ? t.timetable.allDayShort
            : t.agenda.timeUnknown}
        {end && <span>{t.agenda.until(timeLabel(locale, end))}</span>}
      </time>
      <span className="row-text">
        <span className="row-title" title={session.title}>
          {session.title}
        </span>
        <span className="row-subtitle" title={details}>
          <CalendarDays size={12} strokeWidth={2} aria-hidden="true" />
          <span>{details}</span>
        </span>
      </span>
      {onShow && (
        <button
          className="button small"
          aria-label={t.agenda.showSession(session.title)}
          onClick={() => onShow(session)}
        >
          {t.agenda.show}
        </button>
      )}
    </li>
  );
}

export function agendaRange(
  from: string,
  through: string,
): { start: number | null; end: number | null; valid: boolean } {
  const parse = (value: string, nextDay: boolean) => {
    if (!value) return null;
    if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return NaN;
    const [year, month, day] = value.split("-").map(Number);
    const date = new Date(year, month - 1, day);
    if (
      date.getFullYear() !== year ||
      date.getMonth() !== month - 1 ||
      date.getDate() !== day
    )
      return NaN;
    if (nextDay) date.setDate(date.getDate() + 1);
    return date.getTime() / 1000;
  };
  const start = parse(from, false);
  const end = parse(through, true);
  return {
    start,
    end,
    valid:
      (start === null || Number.isFinite(start)) &&
      (end === null || Number.isFinite(end)) &&
      (start === null || end === null || start < end),
  };
}

export function Agenda({
  sites,
  calendarRequest = 0,
  onCalendarRequestHandled,
  timetableSites = [],
  timetableRequest = null,
  onTimetableRequestHandled,
  onFindTimetable,
  onShowSession,
  onOpenDay,
  onOpenEvent,
  onOpenPage,
  onSettings,
}: {
  sites: Site[];
  calendarRequest?: number;
  onCalendarRequestHandled?: (request: number) => void;
  /** Organisations with timetables (the INSP Moodle); empty hides Week. */
  timetableSites?: Site[];
  timetableRequest?: TimetableRequest | null;
  onTimetableRequestHandled?: (request: TimetableRequest) => void;
  onFindTimetable?: (siteId: string) => void;
  onShowSession?: (session: SiteSession) => void;
  onOpenDay: (siteId: string, time: number) => void;
  onOpenEvent?: (event: AgendaEvent) => void;
  /** Shows an organisation's calendar export page in Moodle. */
  onOpenPage?: (siteId: string) => void;
  onSettings: () => void;
}) {
  const { t } = useI18n();
  const [mode, setMode] = useState<AgendaMode>(() =>
    timetableRequest ? "week" : calendarRequest ? "list" : savedAgendaView(),
  );
  useEffect(() => {
    if (timetableRequest) changeMode("week");
  }, [timetableRequest]);
  useEffect(() => {
    if (!calendarRequest || timetableRequest) return;
    if (mode === "list") onCalendarRequestHandled?.(calendarRequest);
    else setMode("list");
  }, [calendarRequest, timetableRequest, mode, onCalendarRequestHandled]);
  const changeMode = (next: AgendaMode) => {
    setMode(next);
    try {
      localStorage.setItem(VIEW_KEY, next);
    } catch {
      // A per-viewer convenience only.
    }
  };
  const showWeek = timetableSites.length > 0 && mode === "week";
  const listing = useListing(sites, ipc.agenda, ipc.refreshAgenda);
  const [siteId, setSiteId] = useState<string | null>(null);
  const [showDates, setShowDates] = useState(false);
  const [from, setFrom] = useState("");
  const [through, setThrough] = useState("");
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const [exported, setExported] = useState<{
    filename: string;
    count: number;
    revealed: boolean;
  } | null>(null);
  const exportPending = useRef(false);
  const [picks, setPicks] = useState<ReminderPick[]>([]);
  const [remindError, setRemindError] = useState<string | null>(null);
  const reloadPicks = useEffectEvent(() => {
    void ipc
      .reminderPicks()
      .then(setPicks)
      .catch(() => {});
  });
  useEffect(() => {
    reloadPicks();
    if (!desktop) return;
    let wanted = true;
    let stop: (() => void) | undefined;
    // Also changes when the assistant adds one, or when one is delivered.
    void listen("reminders://changed", reloadPicks).then((unlisten) => {
      if (wanted) stop = unlisten;
      else unlisten();
    });
    return () => {
      wanted = false;
      stop?.();
    };
  }, []);
  async function remind(
    event: AgendaEvent,
    offset: ReminderPick["offset"],
    on: boolean,
  ) {
    const site = sites.find((s) => s.id === event.siteId);
    if (!site) return;
    setRemindError(null);
    try {
      await ipc.setReminderPick(event, site.userId, offset, on);
    } catch (error) {
      setRemindError(message(error));
    }
    reloadPicks();
  }
  const range = agendaRange(from, through);
  async function exportCalendar() {
    if (exportPending.current || !range.valid) return;
    exportPending.current = true;
    setExporting(true);
    setExportError(null);
    setExported(null);
    try {
      setExported(await ipc.exportAgenda(siteId, range.start, range.end));
    } catch (error) {
      setExportError(message(error));
    } finally {
      exportPending.current = false;
      setExporting(false);
    }
  }
  const shownSites = sites.filter((site) => !siteId || site.id === siteId);
  const shownTimetables = timetableSites.filter((site) =>
    shownSites.some((shown) => shown.id === site.id),
  );
  const upcoming = useUpcomingSessions(
    showWeek || mode === "briefing" || !range.valid ? [] : shownTimetables,
    31,
    range.valid ? { from, through, ...range } : undefined,
  );
  const sessionCount = agendaEntries(
    [],
    upcoming.sessions,
    upcoming.now,
    range,
    "en",
  ).length;
  const failedSessions = upcoming.reads.some(({ result }) => result === null);
  const noSessions =
    upcoming.reads.length > 0 && !failedSessions && sessionCount === 0;
  const hasSavedWeek = upcoming.reads.some(
    ({ result }) => result?.hasSavedWeek,
  );
  const events = listing.items.filter(
    (event) =>
      range.valid &&
      shownSites.some((site) => site.id === event.siteId) &&
      (range.start === null || event.timeStart >= range.start) &&
      (range.end === null || event.timeStart < range.end),
  );
  const failures = sites.filter((site) => listing.errors[site.id]);
  const switcher = (
    <div className="agenda-view-switcher">
      <Segmented
        name="agenda-view"
        legend={t.timetable.viewLegend}
        value={mode === "week" && !showWeek ? "list" : mode}
        options={[
          { value: "list", label: t.agenda.title },
          { value: "briefing", label: t.agenda.briefing.tab },
          ...(timetableSites.length
            ? [{ value: "week" as const, label: t.timetable.tab }]
            : []),
        ]}
        onChange={changeMode}
      />
    </div>
  );
  if (showWeek)
    return (
      <div className="page page-wide">
        <PageHeader title={t.timetable.tab}>{switcher}</PageHeader>
        <Timetable
          sites={timetableSites}
          request={timetableRequest}
          onRequestHandled={onTimetableRequestHandled}
          onFindInMoodle={(id) => onFindTimetable?.(id)}
        />
      </div>
    );
  if (mode === "briefing")
    return (
      <div className="page">
        <PageHeader title={t.agenda.briefing.tab}>
          {switcher}
          <RefreshControl
            sites={shownSites}
            refreshed={listing.refreshed}
            busy={listing.refreshing.length > 0}
            onRefresh={() =>
              void listing.refresh(shownSites.map(({ id }) => id))
            }
          />
        </PageHeader>
        <div className="filter-bar">
          <SiteSelect sites={sites} value={siteId} onChange={setSiteId} />
        </div>
        {(listing.loadError ||
          failures.some((site) => shownSites.includes(site))) && (
          <Notice tone="error">{t.agenda.briefing.refreshFailed}</Notice>
        )}
        <AgendaBriefing
          sites={shownSites}
          timetableSites={shownTimetables}
          events={listing.items.filter((event) =>
            shownSites.some(({ id }) => id === event.siteId),
          )}
          refreshed={listing.refreshed}
          onOpenEvent={
            onOpenEvent ?? ((event) => onOpenDay(event.siteId, event.timeStart))
          }
          onShowSession={onShowSession}
        />
      </div>
    );
  return (
    <div className="page">
      <PageHeader
        title={t.agenda.title}
        detail={
          [
            events.length > 0 && t.agenda.count(events.length),
            sessionCount > 0 && t.timetable.sessions(sessionCount),
          ]
            .filter(Boolean)
            .join(" · ") || undefined
        }
      >
        {switcher}
        <button
          className="button icon"
          title={t.agenda.reminders}
          aria-label={t.agenda.reminders}
          onClick={onSettings}
        >
          <Bell size={14} strokeWidth={2} aria-hidden="true" />
        </button>
        <button
          className="button"
          disabled={
            exporting ||
            !range.valid ||
            listing.refreshing.length > 0 ||
            events.length === 0
          }
          onClick={() => void exportCalendar()}
        >
          <Share size={13} strokeWidth={2} aria-hidden="true" />
          {exporting ? t.agenda.exporting : t.agenda.export}
        </button>
        <RefreshControl
          sites={sites}
          refreshed={listing.refreshed}
          busy={listing.refreshing.length > 0}
          onRefresh={() => void listing.refresh()}
        />
      </PageHeader>
      <div className="filter-bar">
        <SiteSelect sites={sites} value={siteId} onChange={setSiteId} />
        <button
          className="button"
          aria-expanded={showDates}
          aria-controls="agenda-date-filters"
          onClick={() => {
            if (showDates) {
              setFrom("");
              setThrough("");
            }
            setShowDates(!showDates);
          }}
        >
          <CalendarRange size={13} strokeWidth={2} aria-hidden="true" />
          {showDates ? t.agenda.clearDates : t.agenda.dates}
        </button>
      </div>
      {showDates && (
        <div className="filter-bar" id="agenda-date-filters">
          <label className="date-filter">
            {t.agenda.from}
            <span className="text-field compact">
              <input
                type="date"
                value={from}
                onChange={(e) => setFrom(e.target.value)}
              />
            </span>
          </label>
          <label className="date-filter">
            {t.agenda.through}
            <span className="text-field compact">
              <input
                type="date"
                value={through}
                onChange={(e) => setThrough(e.target.value)}
              />
            </span>
          </label>
        </div>
      )}
      {!range.valid && <Notice tone="error">{t.agenda.invalidRange}</Notice>}
      {remindError && (
        <p className="section-message error" role="alert">
          <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
          <ErrorText error={remindError} context="settings" />
        </p>
      )}
      {exportError && (
        <Notice tone="error">
          <ErrorText error={exportError} context="navigation" />
        </Notice>
      )}
      {exported && (
        <Notice tone="success">
          {t.agenda.exported(exported.count, exported.filename)}{" "}
          {exported.revealed ? "" : t.agenda.revealFailed}
        </Notice>
      )}
      {failures.map((site) => (
        <p className="section-message error" role="alert" key={site.id}>
          <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
          <span className="error-text">
            {t.common.refreshFailed(site.name)}
            <span className="error-detail">
              <ErrorText error={listing.errors[site.id]} context="navigation" />
            </span>
          </span>
        </p>
      ))}
      {listing.loadError && (
        <p className="section-message error" role="alert">
          <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
          <ErrorText error={listing.loadError} context="navigation" />
        </p>
      )}
      {failedSessions && (
        <Notice tone="error">{t.agenda.sessionsFailed}</Notice>
      )}
      {sessionCount === 0 &&
      (!listing.loaded ||
        (events.length === 0 && listing.refreshing.length > 0)) ? (
        <Skeleton rows={5} />
      ) : (
        <AgendaList
          events={events}
          sessions={upcoming.sessions}
          range={range}
          hasTimetable={shownTimetables.length > 0}
          now={shownTimetables.length > 0 ? upcoming.now : undefined}
          sites={sites}
          picks={picks}
          onRemind={(event, offset, on) => void remind(event, offset, on)}
          onOpen={(event) => onOpenDay(event.siteId, event.timeStart)}
          onShowSession={onShowSession}
        />
      )}
      {noSessions && (
        <div className="list-actions">
          <span className="section-footnote">
            {hasSavedWeek ? t.agenda.noSessions : t.agenda.noSavedWeek}
          </span>
          {!hasSavedWeek && shownTimetables.length === 1 && onFindTimetable && (
            <button
              className="button small"
              onClick={() => onFindTimetable(shownTimetables[0].id)}
            >
              {t.timetable.findInMoodle}
            </button>
          )}
        </div>
      )}
      <CalendarSubscription
        sites={shownSites}
        request={calendarRequest}
        onOpenPage={onOpenPage}
      />
      <footer className="agenda-footer">
        <span>{t.agenda.timeZone(timeZone())}</span>
        <details className="help-disclosure">
          <summary>{t.agenda.help}</summary>
          <p>{t.agenda.exportHint}</p>
          {shownTimetables.length > 0 && <p>{t.agenda.timetableExportHint}</p>}
          <p>{t.agenda.footnote}</p>
        </details>
      </footer>
    </div>
  );
}

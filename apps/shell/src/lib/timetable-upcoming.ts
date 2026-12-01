import { useEffect, useEffectEvent, useState } from "react";
import type { AgendaEvent, Site } from "../ipc";
import {
  timetable,
  type UpcomingSession,
  type UpcomingSessions,
} from "./timetable";

const SECONDS_PER_DAY = 86_400;
export const TOOLBAR_DAYS = 7;
const parisDate = new Intl.DateTimeFormat("en-CA", {
  timeZone: "Europe/Paris",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
});
const parisHour = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Europe/Paris",
  hour: "2-digit",
  hourCycle: "h23",
});

export function parisToday(now = new Date()): string {
  return parisDate.format(now);
}

export function addIsoDays(day: string, days: number) {
  const date = new Date(`${day}T00:00:00Z`);
  date.setUTCDate(date.getUTCDate() + days);
  return date.toISOString().slice(0, 10);
}

function localDate(day: string) {
  return new Date(`${day}T00:00:00`);
}

function localDay(date: Date) {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

type AgendaDates = {
  from: string;
  through: string;
  start: number | null;
  end: number | null;
};

function readWindow(now: Date, maxDays: number, dates?: AgendaDates) {
  const paris = parisToday(now);
  const local = localDay(now);
  const today = dates && local < paris ? local : paris;
  // Timed sessions are indexed by Paris dates but filtered in the Mac's time zone.
  const parisStart =
    dates?.start != null ? parisToday(new Date(dates.start * 1000)) : today;
  const requested =
    dates?.from && dates.from < parisStart ? dates.from : parisStart;
  const from = requested > today ? requested : today;
  const parisEnd =
    dates?.end != null
      ? parisToday(new Date(dates.end * 1000 - 1))
      : "9999-12-31";
  const through =
    dates?.through && dates.through > parisEnd ? dates.through : parisEnd;
  const days = Math.max(
    0,
    Math.min(
      maxDays,
      (Date.parse(through) - Date.parse(from)) / 86_400_000 + 1,
    ),
  );
  return { from, days };
}

type Account = Pick<Site, "id" | "userId">;
type Read = { account: Account; result: UpcomingSessions | null };
export type SiteSession = UpcomingSession & { siteId: string; userId: number };
const NONE: Read[] = [];

export function useUpcomingSessions(
  accounts: readonly Account[],
  maxDays: number,
  dates?: AgendaDates,
) {
  const [now, setNow] = useState(() => new Date());
  const { from, days } = readWindow(now, maxDays, dates);
  const key = JSON.stringify([
    accounts.map(({ id, userId }) => [id, userId]),
    from,
    days,
  ]);
  const [snapshot, setSnapshot] = useState<{ key: string; reads: Read[] }>();
  const [revision, setRevision] = useState(0);
  const subjects = useEffectEvent(() => accounts);
  useEffect(() => {
    let current = true;
    void Promise.all(
      subjects().map(async (account): Promise<Read> => {
        if (days === 0)
          return {
            account,
            result: { hasSavedWeek: false, coverage: [], sessions: [] },
          };
        try {
          return {
            account,
            result: await timetable.upcoming(
              account.id,
              account.userId,
              from,
              days,
            ),
          };
        } catch {
          return { account, result: null };
        }
      }),
    ).then((reads) => {
      if (current) setSnapshot({ key, reads });
    });
    return () => {
      current = false;
    };
  }, [key, from, days, revision]);

  const hasAccounts = accounts.length > 0;
  useEffect(() => {
    if (!hasAccounts) return;
    let current = true;
    const cleanup: (() => void)[] = [];
    const refresh = () => {
      setNow(new Date());
      setRevision((value) => value + 1);
    };
    for (const listener of [
      timetable.onChanged(refresh),
      timetable.onFocus(refresh),
    ]) {
      void listener
        .then((unlisten) => {
          if (current) cleanup.push(unlisten);
          else unlisten();
        })
        .catch(() => {});
    }
    return () => {
      current = false;
      for (const unlisten of cleanup) unlisten();
    };
  }, [hasAccounts]);

  const reads = snapshot?.key === key ? snapshot.reads : NONE;
  const sessions = reads.flatMap(({ account, result }): SiteSession[] =>
    (result?.sessions ?? []).map((session) => ({
      ...session,
      siteId: account.id,
      userId: account.userId,
    })),
  );
  const next = nextClockTick(now, sessions);
  useEffect(() => {
    const timer = window.setTimeout(
      () => setNow(new Date()),
      Math.max(0, next - Date.now()),
    );
    return () => window.clearTimeout(timer);
  }, [next]);
  return { reads, sessions, now };
}

/** Recalculate when a session begins or ends, or when either calendar day changes. */
function nextClockTick(clock: Date, sessions: readonly UpcomingSession[]) {
  const now = clock.getTime();
  const tomorrow = new Date(clock);
  tomorrow.setHours(24, 0, 0, 0);
  const parisUtc = new Date(`${addIsoDays(parisToday(clock), 1)}T00:00:00Z`);
  const parisMidnight =
    parisUtc.getTime() - Number(parisHour.format(parisUtc)) * 3_600_000;
  let next = Math.min(tomorrow.getTime(), parisMidnight);
  for (const session of sessions) {
    if (session.startAt === null || session.allDay) continue;
    const start = session.startAt;
    for (const at of [
      start - TOOLBAR_DAYS * SECONDS_PER_DAY,
      start,
      session.endAt ?? start + 1,
    ]) {
      if (at * 1000 > now) next = Math.min(next, at * 1000);
    }
  }
  return next;
}

export function nextSessions<T extends UpcomingSession>(
  sessions: readonly T[],
  now: Date,
) {
  const after = Math.floor(now.getTime() / 1000);
  const through = after + TOOLBAR_DAYS * SECONDS_PER_DAY;
  const today = parisToday(now);
  const last = addIsoDays(today, TOOLBAR_DAYS);
  const start = (session: UpcomingSession) =>
    session.allDay ? null : session.startAt;
  return sessions
    .filter((session) => {
      const at = start(session);
      return at === null
        ? session.lastDate >= today && session.date <= last
        : at <= through && (at >= after || (session.endAt ?? at) > after);
    })
    .sort(
      (a, b) =>
        (start(a) ?? Infinity) - (start(b) ?? Infinity) ||
        a.date.localeCompare(b.date) ||
        (a.uid < b.uid ? -1 : Number(a.uid !== b.uid)),
    )
    .slice(0, 4);
}

type AgendaEntry =
  | { kind: "moodle"; event: AgendaEvent; at: number; allDay: false }
  | { kind: "session"; session: SiteSession; at: number; allDay: boolean };

export function agendaEntries(
  events: readonly AgendaEvent[],
  sessions: readonly SiteSession[],
  now: Date,
  range: { start: number | null; end: number | null },
  locale: string,
): AgendaEntry[] {
  const today = localDay(now);
  const nowSeconds = now.getTime() / 1000;
  const entries: AgendaEntry[] = events.map((event) => ({
    kind: "moodle",
    event,
    at: event.timeStart,
    allDay: false,
  }));
  for (const session of sessions) {
    if (!session.allDay && session.startAt !== null) {
      const { startAt, endAt } = session;
      if (
        (startAt < nowSeconds && (endAt ?? startAt) <= nowSeconds) ||
        (range.start !== null && startAt < range.start) ||
        (range.end !== null && startAt >= range.end)
      )
        continue;
      entries.push({ kind: "session", session, at: startAt, allDay: false });
    } else {
      if (session.lastDate < today) continue;
      const begins =
        localDate(session.date < today ? today : session.date).getTime() / 1000;
      const ends = localDate(addIsoDays(session.lastDate, 1)).getTime() / 1000;
      const at = Math.max(begins, range.start ?? begins);
      if (at >= ends || (range.end !== null && at >= range.end)) continue;
      entries.push({ kind: "session", session, at, allDay: true });
    }
  }
  return entries.sort((a, b) => {
    const title = (entry: AgendaEntry) =>
      entry.kind === "moodle" ? entry.event.name : entry.session.title;
    return (
      a.at - b.at ||
      Number(b.allDay) - Number(a.allDay) ||
      Number(a.kind === "moodle") - Number(b.kind === "moodle") ||
      title(a).localeCompare(title(b), locale)
    );
  });
}

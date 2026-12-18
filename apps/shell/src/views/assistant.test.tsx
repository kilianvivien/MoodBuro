import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { I18nProvider } from "../i18n/context";
import {
  AssistantView,
  type AssistantViewProps,
} from "../components/AssistantPanel";
import { contextFrom, withoutMarkers } from "../lib/assistant";
import type { AssistantEntry, AssistantSource } from "../ipc";
import { clampWidth } from "../stores/assistant";

const props: AssistantViewProps = {
  site: undefined,
  provider: "albert",
  hasKey: true,
  consent: false,
  courses: [],
  entries: [],
  draft: "",
  busy: false,
  step: null,
  error: null,
  canRetry: false,
  confirmation: null,
  clearing: false,
  context: "none",
  text: "",
  onText: vi.fn(),
  onContext: vi.fn(),
  onSend: vi.fn(),
  onStop: vi.fn(),
  onRetry: vi.fn(),
  onAnswer: vi.fn(),
  onAskClear: vi.fn(),
  onClear: vi.fn(),
  onSource: vi.fn(),
  onSettings: vi.fn(),
  onClose: vi.fn(),
};
const render = (
  change: Partial<AssistantViewProps> = {},
  locale: "en" | "fr" = "en",
) =>
  renderToStaticMarkup(
    <I18nProvider locale={locale}>
      <AssistantView {...props} {...change} />
    </I18nProvider>,
  );

describe("assistant panel states", () => {
  it("renders an answer's Markdown as elements, never as HTML", () => {
    const html = render({
      entries: [
        {
          role: "assistant",
          text: "Only **one** item:\n\n- the *guide* <b>x</b>\n  - `nested`\n\nUnclosed **marker",
          context: null,
          sources: [],
          notes: [],
        },
      ],
    });
    expect(html).toContain("<strong>one</strong>");
    expect(html).toContain("<em>guide</em> &lt;b&gt;x&lt;/b&gt;");
    expect(html).toContain('<li data-depth="1"><code>nested</code></li>');
    expect(html).toContain("Unclosed **marker");
  });
  it("keeps the numbers of a list split by blank lines or nested bullets", () => {
    const html = render({
      entries: [
        {
          role: "assistant",
          text: "1. First\n  - detail\n2. Second\n\n3. Third",
          context: null,
          sources: [],
          notes: [],
        },
      ],
    });
    expect(html).toContain('<li value="2">Second</li>');
    expect(html).toContain('<li value="3">Third</li>');
    expect(html).toContain('<li data-depth="1">detail</li>');
  });
  it("requires setup without a key and exposes no composer", () => {
    const html = render({ hasKey: false });
    expect(html).not.toContain("<textarea");
    expect(html).toContain("Settings");
    expect(html).not.toContain('role="log"');
  });
  it("allows general chat without a site or context consent in both languages", () => {
    for (const locale of ["en", "fr"] as const) {
      const html = render({}, locale);
      expect(html).toContain("<textarea");
      expect(html).toContain('role="log"');
      expect(html).toContain('value="none"');
      expect(html).not.toContain('value="site"');
      expect(html).toContain("Albert API");
    }
  });
  it("renders streamed answers as escaped text and hides citation markers", () => {
    const html = render({
      busy: true,
      draft: "<script>bad()</script> [course:42]",
    });
    expect(html).toContain("&lt;script&gt;");
    expect(html).not.toContain("[course:42]");
    expect(html).toContain('aria-busy="true"');
  });
  it("previews the exact write target and site in a labelled confirmation", () => {
    const html = render({
      confirmation: {
        request: "r",
        id: "c",
        kind: "mark-read",
        site: "Campus",
        subject: "A specific notification",
        detail: null,
      },
    });
    expect(html).toContain("Mark this notification as read?");
    expect(html).toContain('role="alertdialog"');
    expect(html).toContain("A specific notification");
    expect(html).toContain("Campus");
    expect(html).toContain('aria-describedby="assistant-confirm-body"');
  });
  it("words each confirmation for what it will actually do", () => {
    const ask = (
      kind: "save-file" | "reminder" | "web-search",
      detail: string | null,
      locale: "en" | "fr" = "en",
    ) =>
      render(
        {
          confirmation: {
            request: "r",
            id: "c",
            kind,
            site: "Campus",
            subject: "notes.pdf",
            detail,
          },
        },
        locale,
      );
    const save = ask("save-file", "1400000");
    expect(save).toContain("Save this file to your Mac?");
    expect(save).toContain("notes.pdf");
    expect(save).toContain("(1.4 MB)");
    expect(save).toContain(">Don’t Save<");
    // An unknown size is left out rather than shown as zero.
    expect(ask("save-file", null)).not.toContain("(");
    expect(ask("save-file", "1400000", "fr")).toMatch(/\(1,4\sMo\)/u);
    expect(ask("reminder", "hour")).toContain("1 hour before this deadline?");
    expect(ask("reminder", "day")).toContain("24 hours before this deadline?");
    expect(ask("reminder", "day", "fr")).toContain("24 heures avant");
    // A web search with Moodle context attached shows the exact query first.
    const search = ask("web-search", null);
    expect(search).toContain("Send this web search?");
    expect(search).toContain("notes.pdf");
    expect(search).toContain(">Don’t Search<");
    expect(ask("web-search", null, "fr")).toContain(
      "Lancer cette recherche Web",
    );
  });
  it("offers suggestions only in an empty conversation, and file chips say what they do", () => {
    const empty = render({ suggestions: ["What is due this week?"] });
    expect(empty).toContain('aria-label="Suggested questions"');
    expect(empty).toContain(">What is due this week?<");
    expect(render()).not.toContain("assistant-suggestion");
    const answered = render({
      suggestions: ["What is due this week?"],
      entries: [
        {
          role: "assistant",
          text: "Here.",
          context: null,
          sources: [
            {
              kind: "file",
              id: 1,
              page: "activity",
              value: 42,
              label: "notes.pdf",
              course: 7,
              key: "a".repeat(64),
            },
          ],
          notes: [
            { code: "saved", label: "notes.pdf", age: null, stale: false },
          ],
        },
      ],
    });
    expect(answered).not.toContain("assistant-suggestion");
    expect(answered).toContain("Show the copy saved on this Mac");
    expect(answered).toContain("Saved to your Moodle folder: notes.pdf");
    // The key identifies the file to Rust; it is never shown.
    expect(answered).not.toContain("a".repeat(64));
  });
  it("hides a file marker while the answer streams", () => {
    expect(withoutMarkers("See the notes [file:3]. And [fi")).toBe(
      "See the notes. And",
    );
  });
  it("keeps clear-history confirmation separate from the chat log", () => {
    expect(render({ clearing: true })).toContain(
      'aria-labelledby="assistant-clear-title"',
    );
  });
  it("offers retry only for an unanswered question", () => {
    expect(
      render({
        error: "The AI provider returned an unexpected response.",
        canRetry: true,
      }),
    ).toContain("Try Again");
    expect(
      render({ error: "The AI provider returned an unexpected response." }),
    ).not.toContain(">Try Again<");
  });
});

it("maps explicit context and hides complete and partial source markers", () => {
  expect(contextFrom("none")).toBeNull();
  expect(contextFrom("site")).toEqual({ kind: "site", courseId: null });
  expect(contextFrom("course:42")).toEqual({ kind: "course", courseId: 42 });
  expect(withoutMarkers("Answer [course:42]. [activity:1")).toBe("Answer.");
  expect(withoutMarkers("Keep [ordinary text]")).toBe("Keep [ordinary text]");
  expect(withoutMarkers("At 09:00 [session:3], then [sess")).toBe(
    "At 09:00, then",
  );
});

describe("timetable session cards", () => {
  const session = (
    id: number,
    change: Partial<NonNullable<AssistantSource["session"]>> = {},
  ): AssistantSource => ({
    kind: "session",
    id,
    page: "calendar-day",
    value: null,
    label: id === 1 ? "Droit public" : `Session ${id}`,
    key: `edt-${id}`,
    session: {
      date: "2026-11-16",
      lastDate: "2026-11-16",
      start: "09:00",
      end: "12:30",
      location: "Amphi A",
      allDay: false,
      tentative: false,
      remote: false,
      ...change,
    },
  });
  const answer = (sources: AssistantSource[]): AssistantEntry => ({
    role: "assistant",
    text: "Your classes.",
    context: null,
    sources,
    notes: [{ code: "timetable", label: null, age: null, stale: false }],
  });
  it("shows each cited session as a card with its Paris day, times and room", () => {
    const html = render({ entries: [answer([session(1)])] });
    expect(html).toContain('class="assistant-sessions"');
    expect(html).toContain('aria-label="Timetable sessions"');
    expect(html).toContain("Mon 16 Nov · 09:00–12:30");
    expect(html).toContain(">Droit public<");
    expect(html).toContain(">Amphi A<");
    expect(html).toContain("Show in Timetable: Droit public");
    expect(html).toContain("Checked the timetable weeks saved on this Mac");
    // Sessions are cards, not chips, and never hide behind "more".
    expect(html).not.toContain('class="assistant-sources"');
  });
  it("marks tentative, remote, all-day and multi-day sessions in French", () => {
    const html = render(
      {
        entries: [
          answer([
            session(2, { tentative: true, remote: true, location: null }),
            session(3, {
              allDay: true,
              start: null,
              end: null,
              lastDate: "2026-11-18",
            }),
          ]),
        ],
      },
      "fr",
    );
    expect(html).toContain('data-tentative="true"');
    expect(html).toContain("À distance · Provisoire");
    expect(html).toContain("lun. 16 nov. – mer. 18 nov. · Toute la journée");
    expect(html).toContain("Afficher dans l’emploi du temps");
  });
  it("keeps other sources as chips beside the cards", () => {
    const html = render({
      entries: [
        answer([
          session(1),
          {
            kind: "course",
            id: 4,
            page: "course",
            value: 4,
            label: "Institutions",
          },
        ]),
      ],
    });
    expect(html).toContain('class="assistant-sessions"');
    expect(html).toContain('class="assistant-sources"');
    expect(html).toContain("Open in Moodle: Institutions");
  });
});

it("clamps separator geometry including non-finite values", () => {
  expect(clampWidth(10)).toBe(280);
  expect(clampWidth(900)).toBe(520);
  expect(clampWidth(NaN)).toBe(340);
  expect(clampWidth(Infinity)).toBe(340);
});

describe("web search", () => {
  const web: AssistantSource = {
    kind: "web",
    id: 1,
    page: "web",
    value: null,
    label: "Student housing aid",
    url: "https://example.org/housing",
  };
  const searched: AssistantEntry = {
    role: "assistant",
    text: "You may be eligible.",
    context: null,
    sources: [web],
    notes: [
      { code: "web", label: "student housing aid", age: null, stale: false },
    ],
  };
  it("shows cited pages as browser chips and each query under the answer", () => {
    const html = render({ entries: [searched] });
    expect(html).toContain("Open in your browser: Student housing aid");
    expect(html).toContain("Searched the web for “student housing aid”");
    // The address itself is never part of the chip.
    expect(html).not.toContain("https://example.org/housing");
    const fr = render({ entries: [searched] }, "fr");
    expect(fr).toContain("Ouvrir dans le navigateur");
    expect(fr).toContain("Recherche sur le Web");
  });
  it("words empty, declined, unavailable and rate-limited searches", () => {
    const notes = (
      code:
        | "web-empty"
        | "web-declined"
        | "web-unavailable"
        | "web-unsupported"
        | "web-limited",
    ) =>
      render({
        entries: [
          {
            ...searched,
            sources: [],
            notes: [{ code, label: "q", age: null, stale: false }],
          },
        ],
      });
    expect(notes("web-empty")).toContain("found no pages to cite");
    expect(notes("web-unavailable")).toContain("Web search was unavailable");
    expect(notes("web-unsupported")).toContain("can’t run web search");
    expect(notes("web-limited")).toContain("rate limited");
    expect(notes("web-declined")).toContain("Web search not sent");
  });
  it("says in an empty conversation that web search is on", () => {
    expect(render({ webSearch: true })).toContain("Web search is on");
    expect(render()).not.toContain("Web search is on");
  });
  it("hides web markers while the answer streams", () => {
    expect(withoutMarkers("Public info [web:2]. More [we")).toBe(
      "Public info. More",
    );
    expect(withoutMarkers("Due [assignment:4].")).toBe("Due.");
  });
});

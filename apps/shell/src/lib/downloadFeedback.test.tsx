import { renderToStaticMarkup } from "react-dom/server";
import { expect, it, vi } from "vitest";
import { DownloadStatus } from "../components/DownloadStatus";
import { I18nProvider } from "../i18n/context";
import type { DownloadFeedback } from "../ipc";
import { updateTransfers, updateProgress } from "./downloadFeedback";

const item = (id: string): DownloadFeedback => ({
  id,
  siteId: "site",
  userId: 1,
  filename: id + ".pdf",
  state: "downloading",
});

it("keeps the active download visible when another finishes and ignores late progress", () => {
  const first = item("one");
  const second = item("two");
  const active = updateTransfers([first], second);
  const completed = updateTransfers(active, { ...second, state: "complete" });
  expect(completed[0]).toEqual(first);
  const result = updateProgress(completed, [
    { id: "two", received: 12, total: 24 },
    { id: "one", received: 100, total: 200 },
  ]);
  expect(result[0].progress?.received).toBe(100);
  expect(result[1].progress).toBeUndefined();
  expect(
    updateTransfers(result, { ...first, state: "cancelled" })[0].state,
  ).toBe("cancelled");
});

it.each(["en", "fr"] as const)(
  "shows progress with known or unknown length and distinguishes pending indexing in %s",
  (locale) => {
    const render = (value: DownloadFeedback) =>
      renderToStaticMarkup(
        <I18nProvider locale={locale}>
          <DownloadStatus item={value} onOpen={vi.fn()} onDismiss={vi.fn()} />
        </I18nProvider>,
      );
    const file = item("notes");
    const progress = { id: file.id, received: 250000, total: 500000 };
    const known = render({ ...file, progress });
    expect(known).toMatch(/50\s*%/);
    expect(known).toContain('role="status"');
    expect(known).toContain("notes.pdf");
    expect(
      render({ ...file, progress: { ...progress, total: null } }),
    ).toContain("250");
    expect(render({ ...file, state: "unindexed" })).toContain(
      locale === "en" ? "retry indexing" : "réessaiera",
    );
  },
);

// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n/context";
import { RemoveConfirmation } from "./Settings";

it.each(["en", "fr"] as const)(
  "keeps removal choices independent and opt-in (%s)",
  async (locale) => {
    vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
    const container = document.body.appendChild(document.createElement("div"));
    const root = createRoot(container);
    const confirm = vi.fn();
    const cancel = vi.fn();
    try {
      await act(async () =>
        root.render(
          <I18nProvider locale={locale}>
            <RemoveConfirmation
              site={{
                id: "s",
                userId: 1,
                name: "Example",
                fullName: "Learner",
                wwwroot: "https://example.org",
              }}
              onConfirm={confirm}
              onCancel={cancel}
              removing={false}
            />
          </I18nProvider>,
        ),
      );
      const boxes = Array.from(container.querySelectorAll("input"));
      expect(boxes.map((box) => box.checked)).toEqual([false, false, false]);
      expect(boxes.every((box) => box.labels?.[0].textContent?.trim())).toBe(
        true,
      );
      const buttons = container.querySelectorAll("button");
      expect(document.activeElement).toBe(buttons[0]);
      await act(async () => boxes[0].click());
      await act(async () => boxes[2].click());
      await act(async () => buttons[1].click());
      expect(confirm).toHaveBeenCalledWith({
        downloads: true,
        offline: false,
        exportHistory: true,
      });
      boxes[1].dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      );
      expect(cancel).toHaveBeenCalledOnce();
    } finally {
      await act(async () => root.unmount());
      container.remove();
      vi.unstubAllGlobals();
    }
  },
);

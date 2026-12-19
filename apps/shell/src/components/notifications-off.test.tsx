import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { I18nProvider } from "../i18n/context";
import { NotificationsOffNotice } from "./NotificationsOff";
import type { NotificationPermission } from "../ipc";

const render = (
  permission: NotificationPermission,
  failed = false,
  locale: "en" | "fr" = "en",
) =>
  renderToStaticMarkup(
    <I18nProvider locale={locale}>
      <NotificationsOffNotice
        permission={permission}
        failed={failed}
        onOpen={vi.fn()}
      />
    </I18nProvider>,
  );

describe("notifications turned off in System Settings", () => {
  it("stays hidden unless macOS reports them off", () => {
    expect(render("on")).toBe("");
    expect(render("unknown")).toBe("");
  });
  it("explains the consequence and offers System Settings in both languages", () => {
    const html = render("off");
    expect(html).toContain('role="status"');
    expect(html).toContain("turned off in System Settings");
    expect(html).toContain(">Open System Settings</button>");
    const fr = render("off", false, "fr");
    expect(fr).toContain("désactivées dans Réglages Système");
    expect(fr).toContain(">Ouvrir Réglages Système</button>");
  });
  it("becomes an alert when System Settings could not be opened", () => {
    expect(render("off", true)).toContain('role="alert"');
  });
});

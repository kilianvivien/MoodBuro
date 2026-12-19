import { Updates } from "../components/Updates";
import { DesktopPreferences } from "../components/DesktopPreferences";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Segmented, Switch } from "../components/ui";
import {
  ArrowDown,
  ArrowUp,
  Bell,
  Building2,
  CalendarDays,
  CircleAlert,
  CircleCheck,
  Files,
  Languages,
  LoaderCircle,
  Monitor,
  Moon,
  Plus,
  SlidersHorizontal,
  Sparkles,
  Sun,
} from "lucide-react";
import {
  ipc,
  message,
  type Appearance,
  type FileHandling,
  type Language,
  type RemovalChoices,
  type Site,
} from "../ipc";
import { useSites } from "../stores/sites";
import type { Connection } from "../lib/connection";
import { displayHost, initials } from "../lib/site";
import { useI18n } from "../i18n/context";
import { ErrorText } from "../i18n/ErrorText";
import type { ErrorContext } from "../i18n/errors";

/** Outcome of the last account action; errors stay raw until rendered. */
export type Notice =
  | { tone: "success"; text: string }
  | { tone: "error"; error: string; context: ErrorContext };

import { settingsSections, type SettingsSection } from "./settingsSections";
import { NotificationsOff } from "../components/NotificationsOff";
export { settingsSections, type SettingsSection };
const categoryIcons: Record<SettingsSection, typeof SlidersHorizontal> = {
  general: SlidersHorizontal,
  files: Files,
  notifications: Bell,
  assistant: Sparkles,
  inspcal: CalendarDays,
  organisations: Building2,
};

const appearanceIcons: Record<Appearance, typeof Sun> = {
  system: Monitor,
  light: Sun,
  dark: Moon,
};
const languageOptions: readonly Language[] = ["system", "fr", "en"];
const handlingOptions: readonly FileHandling[] = ["inline", "save", "open"];
/** The file types with a handling preference, in display order. */
const fileKinds = ["pdf", "images"] as const;
export type FileKind = (typeof fileKinds)[number];

export function RemoveConfirmation({
  site,
  removing,
  onCancel,
  onConfirm,
}: {
  site: Site;
  removing: boolean;
  onCancel: () => void;
  onConfirm: (choices: RemovalChoices) => void;
}) {
  const { t } = useI18n();
  const [choices, setChoices] = useState<RemovalChoices>({
    downloads: false,
    offline: false,
    exportHistory: false,
  });
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => cancel.current?.focus(), []);
  const titleId = `remove-${site.id}-title`;
  return (
    <div
      className="confirm"
      role="alertdialog"
      aria-labelledby={titleId}
      aria-describedby={`remove-${site.id}-body`}
      onKeyDown={(event) => {
        if (event.key === "Escape" && !removing) {
          // Close only the confirmation, not Settings itself.
          event.preventDefault();
          event.stopPropagation();
          onCancel();
        }
      }}
    >
      <p id={titleId} className="confirm-title">
        {t.settings.removeTitle(site.name)}
      </p>
      <p id={`remove-${site.id}-body`} className="confirm-body">
        {t.settings.removeBody}
      </p>
      {(["downloads", "offline", "exportHistory"] as const).map((key) => (
        <div className="confirm-body" key={key}>
          <label>
            <input
              type="checkbox"
              checked={choices[key]}
              disabled={removing}
              onChange={(event) =>
                setChoices({ ...choices, [key]: event.target.checked })
              }
            />{" "}
            {t.settings.removal[key]}
          </label>
        </div>
      ))}
      <div className="confirm-actions">
        <button
          ref={cancel}
          className="button"
          onClick={onCancel}
          disabled={removing}
        >
          {t.settings.cancel}
        </button>
        <button
          className="button destructive"
          onClick={() => onConfirm(choices)}
          disabled={removing}
        >
          {removing && (
            <LoaderCircle
              className="spin"
              size={14}
              strokeWidth={2}
              aria-hidden="true"
            />
          )}
          {t.settings.confirmRemove}
        </button>
      </div>
    </div>
  );
}

function SiteRow({
  site,
  connection,
  onOpen,
  onReauthenticate,
  onRemove,
  order,
}: {
  order?: {
    first: boolean;
    last: boolean;
    busy: boolean;
    move: (direction: -1 | 1) => void;
  };
  site: Site;
  connection: Connection;
  onOpen: () => void;
  onReauthenticate: () => void;
  onRemove: (choices: RemovalChoices) => Promise<boolean>;
}) {
  const { t } = useI18n();
  const refresh = useSites((state) => state.refresh);
  const [shortLabel, setShortLabel] = useState(site.shortLabel ?? "");
  const [labelBusy, setLabelBusy] = useState(false);
  const [labelError, setLabelError] = useState<string | null>(null);
  const [labelSaved, setLabelSaved] = useState(false);
  async function saveLabel(event: React.FormEvent) {
    event.preventDefault();
    setLabelBusy(true);
    setLabelError(null);
    setLabelSaved(false);
    try {
      const saved = await ipc.setShortLabel(site.id, shortLabel);
      setShortLabel(saved ?? "");
      await refresh();
      setLabelSaved(true);
    } catch (cause) {
      setLabelError(message(cause));
    } finally {
      setLabelBusy(false);
    }
  }
  const [confirming, setConfirming] = useState(false);
  const [removing, setRemoving] = useState(false);
  const removeButton = useRef<HTMLButtonElement>(null);
  const signingIn =
    connection.phase !== "idle" && connection.siteId === site.id;
  const busy = connection.phase !== "idle";

  async function confirm(choices: RemovalChoices) {
    setRemoving(true);
    // On success this row unmounts; only restore state when removal failed.
    if (!(await onRemove(choices))) {
      setRemoving(false);
      setConfirming(false);
      removeButton.current?.focus();
    }
  }

  return (
    <li className="site-row">
      <div className="site-row-main">
        <span className="row-avatar" aria-hidden="true">
          {site.shortLabel || initials(site.name)}
        </span>
        <div className="row-text">
          <span className="row-title">{site.name}</span>
          <span className="row-subtitle">
            {[site.fullName, displayHost(site.wwwroot)]
              .filter(Boolean)
              .join(" · ")}
          </span>
          {signingIn && (
            <span className="row-status" role="status">
              <LoaderCircle
                className="spin"
                size={12}
                strokeWidth={2}
                aria-hidden="true"
              />
              {connection.phase === "checking"
                ? t.settings.connecting
                : t.settings.continueInWindow}
            </span>
          )}
        </div>
        {!confirming && (
          <div className="row-actions">
            {order && (
              <>
                <button
                  className="button small icon"
                  title={t.settings.moveUp(site.name)}
                  aria-label={t.settings.moveUp(site.name)}
                  disabled={order.first || order.busy || busy}
                  onClick={() => order.move(-1)}
                >
                  <ArrowUp size={14} aria-hidden="true" />
                </button>
                <button
                  className="button small icon"
                  title={t.settings.moveDown(site.name)}
                  aria-label={t.settings.moveDown(site.name)}
                  disabled={order.last || order.busy || busy}
                  onClick={() => order.move(1)}
                >
                  <ArrowDown size={14} aria-hidden="true" />
                </button>
              </>
            )}
            <button className="button" onClick={onOpen}>
              {t.settings.open}
            </button>
            <button
              className="button"
              onClick={onReauthenticate}
              disabled={busy}
              aria-label={t.settings.signInAgainLabel(site.name)}
            >
              {t.settings.signInAgain}
            </button>
            <button
              ref={removeButton}
              className="button"
              onClick={() => setConfirming(true)}
              disabled={signingIn}
              aria-label={t.settings.removeLabel(site.name)}
            >
              {t.settings.remove}
            </button>
          </div>
        )}
      </div>
      {!confirming && (
        <form
          className="site-label-editor"
          onSubmit={(event) => void saveLabel(event)}
        >
          <div className="row-text">
            <label htmlFor={`label-${site.id}`}>{t.settings.shortLabel}</label>
            <span id={`label-hint-${site.id}`} className="label-hint">
              {t.settings.shortLabelHint}
            </span>
            {labelSaved && (
              <span className="label-feedback success" role="status">
                <CircleCheck size={12} strokeWidth={2} aria-hidden="true" />
                {t.settings.labelSaved}
              </span>
            )}
            {labelError && (
              <span className="label-feedback error" role="alert">
                <CircleAlert size={12} strokeWidth={2} aria-hidden="true" />
                <ErrorText error={labelError} context="settings" />
              </span>
            )}
          </div>
          <div className="site-label-controls">
            <div
              className="text-field compact"
              data-disabled={labelBusy || undefined}
            >
              <input
                id={`label-${site.id}`}
                value={shortLabel}
                maxLength={4}
                placeholder={initials(site.name)}
                onChange={(event) => {
                  setShortLabel(event.target.value);
                  setLabelSaved(false);
                }}
                disabled={labelBusy}
                aria-describedby={`label-hint-${site.id}`}
                autoComplete="off"
                spellCheck={false}
              />
            </div>
            <button
              className="button small"
              disabled={labelBusy || shortLabel === (site.shortLabel ?? "")}
            >
              {t.settings.saveLabel}
            </button>
          </div>
        </form>
      )}
      {confirming && (
        <RemoveConfirmation
          site={site}
          removing={removing}
          onCancel={() => {
            setConfirming(false);
            removeButton.current?.focus();
          }}
          onConfirm={(choices) => void confirm(choices)}
        />
      )}
    </li>
  );
}

export function Settings({
  desktop,
  sites,
  appearance,
  appearanceSaving,
  language,
  languageSaving,
  globalShortcut,
  globalShortcutSaving,
  shortcutUnavailable,
  files,
  filesSaving,
  settingsError,
  settingsErrorIn,
  connection,
  accountMessage,
  onAppearance,
  onLanguage,
  onGlobalShortcut,
  retentionDays,
  retentionSaving,
  onRetention,
  onFileHandling,
  onOpenSite,
  onReauthenticate,
  onRemove,
  onAdd,
  reminders,
  assistant,
  timetable,
  section,
  onSection,
}: {
  reminders?: ReactNode;
  assistant?: ReactNode;
  /** Settings › InspCal, only when the school's Moodle is added. */
  timetable?: ReactNode;
  section?: SettingsSection;
  onSection?: (section: SettingsSection) => void;
  desktop: boolean;
  sites: Site[];
  appearance: Appearance;
  appearanceSaving: boolean;
  language: Language;
  languageSaving: boolean;
  globalShortcut: boolean;
  globalShortcutSaving: boolean;
  /** The saved shortcut could not be registered when the app started. */
  shortcutUnavailable: boolean;
  files: Record<FileKind, FileHandling>;
  filesSaving: Record<FileKind, boolean>;
  /** Raw backend message from loading or saving a setting. */
  settingsError: string | null;
  /** The group the failed setting belongs to. */
  settingsErrorIn: "general" | "files";
  connection: Connection;
  /** Outcome of the last account action, announced under the list. */
  accountMessage: Notice | null;
  onAppearance: (value: Appearance) => void;
  onLanguage: (value: Language) => void;
  onGlobalShortcut: (enabled: boolean) => void;
  retentionDays: 0 | 30 | 90;
  retentionSaving: boolean;
  onRetention: (days: 0 | 30 | 90) => void;
  onFileHandling: (kind: FileKind, value: FileHandling) => void;
  onOpenSite: (id: string) => void;
  onReauthenticate: (id: string) => void;
  onRemove: (
    id: string,
    userId: number,
    choices: RemovalChoices,
  ) => Promise<boolean>;
  onAdd: () => void;
}) {
  const [localSection, setLocalSection] = useState<SettingsSection>("general");
  const sections = settingsSections.filter(
    (id) => id !== "inspcal" || Boolean(timetable),
  );
  const wanted = section ?? localSection;
  const selected = sections.includes(wanted) ? wanted : "general";
  const choose = onSection ?? setLocalSection;
  const tabs = useRef<HTMLDivElement>(null);
  const panel = (id: SettingsSection) => ({
    id: `settings-${id}-panel`,
    role: "tabpanel",
    hidden: selected !== id,
    "aria-labelledby": `settings-${id}-tab`,
    className: "settings-panel",
  });
  const [orderBusy, setOrderBusy] = useState(false);
  const [orderError, setOrderError] = useState<string | null>(null);
  const orderPending = useRef(false);
  async function moveSite(id: string, direction: -1 | 1) {
    if (orderPending.current) return;
    orderPending.current = true;
    setOrderBusy(true);
    setOrderError(null);
    try {
      await ipc.moveSite(id, direction);
      await useSites.getState().refresh();
    } catch (error) {
      setOrderError(message(error));
    } finally {
      orderPending.current = false;
      setOrderBusy(false);
    }
  }
  const { t } = useI18n();
  return (
    <div className="settings">
      {!desktop && (
        <p className="preview-banner" role="note">
          {t.settings.previewBanner}
        </p>
      )}

      <div
        className="settings-tabs"
        ref={tabs}
        role="tablist"
        aria-label={t.settings.sectionsLabel}
        onKeyDown={(event) => {
          const direction =
            event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
          const index = sections.indexOf(selected);
          const next =
            event.key === "Home"
              ? 0
              : event.key === "End"
                ? sections.length - 1
                : direction
                  ? (index + direction + sections.length) % sections.length
                  : null;
          if (next != null) {
            event.preventDefault();
            choose(sections[next]);
            tabs.current
              ?.querySelectorAll<HTMLButtonElement>('[role="tab"]')
              .item(next)
              ?.focus();
          }
        }}
      >
        {sections.map((id) => {
          const Icon = categoryIcons[id];
          return (
            <button
              key={id}
              id={`settings-${id}-tab`}
              role="tab"
              aria-selected={selected === id}
              aria-controls={`settings-${id}-panel`}
              tabIndex={selected === id ? 0 : -1}
              onClick={() => choose(id)}
            >
              <Icon size={18} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.settings.sections[id]}</span>
            </button>
          );
        })}
      </div>
      <div {...panel("general")}>
        <section aria-labelledby="general-heading">
          <h2 id="general-heading" className="section-title">
            {t.settings.general}
          </h2>
          <div className="group">
            <div className="group-row">
              <div className="row-text">
                <span className="row-title">{t.settings.theme}</span>
                <span className="row-subtitle">{t.settings.themeHint}</span>
              </div>
              <Segmented
                name="appearance"
                legend={t.settings.theme}
                value={appearance}
                disabled={appearanceSaving}
                onChange={onAppearance}
                options={(["system", "light", "dark"] as const).map((value) => {
                  const Icon = appearanceIcons[value];
                  return {
                    value,
                    label: (
                      <>
                        <Icon size={14} strokeWidth={1.75} aria-hidden="true" />
                        {t.settings.appearance[value]}
                      </>
                    ),
                  };
                })}
              />
            </div>
            <div className="group-row">
              <div className="row-text">
                <span className="row-title">{t.settings.language}</span>
                <span className="row-subtitle">{t.settings.languageHint}</span>
              </div>
              <Segmented
                name="language"
                legend={t.settings.language}
                value={language}
                disabled={languageSaving}
                onChange={onLanguage}
                options={languageOptions.map((value) => ({
                  value,
                  // Language names read in their own language, as on macOS.
                  lang: value === "system" ? undefined : value,
                  label:
                    value === "system" ? (
                      <>
                        <Languages
                          size={14}
                          strokeWidth={1.75}
                          aria-hidden="true"
                        />
                        {t.settings.languages.system}
                      </>
                    ) : (
                      t.settings.languages[value]
                    ),
                }))}
              />
            </div>
            <div className="group-row">
              <div className="row-text">
                <span className="row-title">{t.settings.globalShortcut}</span>
                <span className="row-subtitle">
                  {t.settings.globalShortcutHint}
                </span>
              </div>
              <Switch
                id="global-shortcut"
                label={t.settings.globalShortcut}
                checked={globalShortcut}
                disabled={globalShortcutSaving}
                onChange={onGlobalShortcut}
              />
            </div>
          </div>
          {settingsError && settingsErrorIn === "general" && (
            <p className="section-message error" role="alert">
              <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
              <ErrorText error={settingsError} context="settings" />
            </p>
          )}
          {globalShortcut && shortcutUnavailable && (
            <p className="section-message error" role="status">
              <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
              {t.settings.shortcutUnavailable}
            </p>
          )}
          {globalShortcut && (
            <p className="section-footnote">{t.settings.shortcutFootnote}</p>
          )}
        </section>

        <DesktopPreferences />
        <Updates />
      </div>
      <div {...panel("files")}>
        <section aria-labelledby="files-heading">
          <h2 id="files-heading" className="section-title">
            {t.settings.files}
          </h2>
          <div className="group">
            {fileKinds.map((kind) => (
              <div className="group-row" key={kind}>
                <div className="row-text">
                  <span className="row-title">{t.settings[kind]}</span>
                  <span className="row-subtitle">
                    {t.settings[`${kind}Hint`]}
                  </span>
                </div>
                <Segmented
                  name={`handling-${kind}`}
                  legend={t.settings[kind]}
                  value={files[kind]}
                  disabled={filesSaving[kind]}
                  onChange={(value) => onFileHandling(kind, value)}
                  options={handlingOptions.map((value) => ({
                    value,
                    label: t.settings.handling[value],
                  }))}
                />
              </div>
            ))}
            <div className="group-row">
              <div className="row-text">
                <span className="row-title">{t.settings.retention}</span>
                <span className="row-subtitle">{t.settings.retentionHint}</span>
              </div>
              <Segmented
                name="retention"
                legend={t.settings.retention}
                value={String(retentionDays)}
                disabled={retentionSaving}
                onChange={(value) =>
                  onRetention(value === "30" ? 30 : value === "90" ? 90 : 0)
                }
                options={[
                  { value: "0", label: t.settings.retentionOff },
                  { value: "30", label: t.settings.retention30 },
                  { value: "90", label: t.settings.retention90 },
                ]}
              />
            </div>
          </div>
          {settingsError && settingsErrorIn === "files" && (
            <p className="section-message error" role="alert">
              <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
              <ErrorText error={settingsError} context="settings" />
            </p>
          )}
          <details className="help-disclosure section-footnote">
            <summary>{t.common.details}</summary>
            <p>{t.settings.filesFootnote}</p>
          </details>
        </section>
      </div>
      <div {...panel("notifications")}>
        <NotificationsOff />
        {reminders}
      </div>
      <div {...panel("assistant")}>{assistant}</div>
      {timetable && <div {...panel("inspcal")}>{timetable}</div>}
      <div {...panel("organisations")}>
        <section aria-labelledby="accounts-heading">
          <div className="section-header">
            <h2 id="accounts-heading" className="section-title">
              {t.settings.organisations}
            </h2>
            <span className="section-count">
              {t.settings.siteCount(sites.length)}
            </span>
          </div>
          {orderError && (
            <p className="section-message error" role="alert">
              <ErrorText error={orderError} context="settings" />
            </p>
          )}
          <div className="group">
            {sites.length > 0 ? (
              <ul className="site-rows" role="list">
                {sites.map((site, index) => (
                  <SiteRow
                    key={`${site.id}:${site.userId}`}
                    site={site}
                    order={{
                      first: index === 0,
                      last: index === sites.length - 1,
                      busy: orderBusy,
                      move: (direction) => void moveSite(site.id, direction),
                    }}
                    connection={connection}
                    onOpen={() => onOpenSite(site.id)}
                    onReauthenticate={() => onReauthenticate(site.id)}
                    onRemove={(choices) =>
                      onRemove(site.id, site.userId, choices)
                    }
                  />
                ))}
              </ul>
            ) : (
              <p className="group-empty">{t.settings.empty}</p>
            )}
            <div className="group-row group-footer">
              <button className="button" onClick={onAdd}>
                <Plus size={14} strokeWidth={2} aria-hidden="true" />
                {t.settings.add}
              </button>
            </div>
          </div>
          {accountMessage && (
            <p
              className={`section-message ${accountMessage.tone}`}
              role={accountMessage.tone === "error" ? "alert" : "status"}
            >
              {accountMessage.tone === "error" ? (
                <>
                  <CircleAlert size={14} strokeWidth={2} aria-hidden="true" />
                  <ErrorText
                    error={accountMessage.error}
                    context={accountMessage.context}
                  />
                </>
              ) : (
                <>
                  <CircleCheck size={14} strokeWidth={2} aria-hidden="true" />
                  {accountMessage.text}
                </>
              )}
            </p>
          )}
          <details className="help-disclosure section-footnote">
            <summary>{t.common.details}</summary>
            <p>{t.settings.orderHint}</p>
            <p>{t.settings.footnote}</p>
          </details>
        </section>
      </div>
    </div>
  );
}

import { useEffect, useState } from "react";
import { version as appVersion } from "../../package.json";
import { updates, type UpdateStatus } from "../ipc";
import { useI18n } from "../i18n/context";
import { Switch } from "./ui";
const busyPhase = (phase: string) =>
  ["checking", "downloading", "installing"].includes(phase);
const same = (a: UpdateStatus | null, b: UpdateStatus) =>
  a !== null &&
  (Object.keys(b) as (keyof UpdateStatus)[]).every((key) => a[key] === b[key]);

export function Updates() {
  const { t } = useI18n();
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  // Restarted by each action, so progress shows at once after Check Now.
  const [poll, setPoll] = useState(0);
  useEffect(() => {
    let alive = true;
    let timer = 0;
    // Every second while an update is in progress (for its progress bar), and
    // only now and then otherwise; an unchanged status does not re-render.
    const refresh = () => {
      void updates
        .status()
        .then((next) => {
          if (!alive) return;
          setStatus((current) => (same(current, next) ? current : next));
          timer = window.setTimeout(
            refresh,
            busyPhase(next.phase) ? 1000 : 10000,
          );
        })
        .catch(() => {
          if (!alive) return;
          setFailed(true);
          timer = window.setTimeout(refresh, 10000);
        });
    };
    refresh();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [poll]);
  async function action(fn: () => Promise<void>) {
    setBusy(true);
    setFailed(false);
    try {
      await fn();
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
      setPoll((n) => n + 1);
    }
  }
  const working = busy || busyPhase(status?.phase ?? "");
  const phases = t.updates.phases;
  const phase = status?.phase ?? "idle";
  return (
    <section aria-labelledby="updates-heading">
      <h2 id="updates-heading" className="section-title">
        {t.updates.title}
      </h2>
      <div className="group">
        <div className="group-row">
          <span className="row-title">{t.updates.installedVersion}</span>
          <span className="row-subtitle">{appVersion}</span>
        </div>
        <div className="group-row">
          <label htmlFor="automatic-updates" className="row-text">
            <span className="row-title">{t.updates.automatic}</span>
            <span className="row-subtitle">{t.updates.cadence}</span>
          </label>
          <Switch
            id="automatic-updates"
            checked={status?.automatic ?? true}
            disabled={working || !status?.configured}
            onChange={(on) => void action(() => updates.preference(on))}
          />
        </div>
        <div className="group-row">
          <div className="row-text" role="status" aria-live="polite">
            {status?.version && (
              <span className="row-title">
                {t.updates.version(status.version)}
              </span>
            )}
            <span className="row-subtitle">
              {phases[phase as keyof typeof phases] ?? phases.idle}
            </span>
            {phase === "downloading" && (
              <progress
                aria-label={phases.downloading}
                value={status?.total ? status.received : undefined}
                max={status?.total ?? undefined}
              />
            )}
          </div>
          <div className="row-actions">
            {phase === "ready" ? (
              <button
                className="button"
                disabled={working}
                onClick={() => void action(updates.restart)}
              >
                {t.updates.restart}
              </button>
            ) : (
              <>
                <button
                  className="button"
                  disabled={working || !status?.configured}
                  onClick={() => void action(updates.check)}
                >
                  {t.updates.check}
                </button>
                {status?.version &&
                  ["available", "installFailed"].includes(phase) && (
                    <button
                      className="button"
                      disabled={working}
                      onClick={() => void action(updates.install)}
                    >
                      {t.updates.install}
                    </button>
                  )}
              </>
            )}
          </div>
        </div>
        {status?.notes && (
          <div className="group-row">
            <div className="row-text">
              <p className="update-notes">{status.notes}</p>
            </div>
          </div>
        )}
      </div>
      {failed && <p role="alert">{phases.error}</p>}
    </section>
  );
}

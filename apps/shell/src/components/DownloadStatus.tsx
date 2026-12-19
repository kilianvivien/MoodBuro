import { CircleAlert, CircleCheck, LoaderCircle, X } from "lucide-react";
import { useI18n } from "../i18n/context";
import type { DownloadFeedback } from "../ipc";
import { fileSize } from "../lib/assistant";

export function DownloadStatus({
  item,
  onOpen,
  onDismiss,
}: {
  item: DownloadFeedback;
  onOpen?: () => void;
  onDismiss?: () => void;
}) {
  const { t, locale } = useI18n();
  const active = item.state === "downloading";
  const progress = active && item.progress;
  const amount =
    progress && progress.received > 0
      ? progress.total && progress.total > 0
        ? new Intl.NumberFormat(locale, { style: "percent" }).format(
            Math.min(1, progress.received / progress.total),
          )
        : fileSize(locale, progress.received)
      : null;
  const status = t.downloads.feedback[item.state](item.filename);
  const Icon = active
    ? LoaderCircle
    : item.state === "complete"
      ? CircleCheck
      : CircleAlert;
  return (
    <div className="download-feedback" data-state={item.state}>
      <Icon
        className={active ? "spin" : undefined}
        size={16}
        strokeWidth={1.75}
        aria-hidden="true"
      />
      <button
        className="download-feedback-link"
        onClick={onOpen}
        title={`${status}\n${t.toolbar.downloads}`}
      >
        {amount && <span>{amount} · </span>}
        <span role="status">{status}</span>
      </button>
      <button
        className="tool small"
        aria-label={t.toolbar.dismissLabel}
        title={t.toolbar.dismiss}
        onClick={onDismiss}
      >
        <X size={13} aria-hidden="true" />
      </button>
    </div>
  );
}

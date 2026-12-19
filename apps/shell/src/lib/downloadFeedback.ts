import type { DownloadFeedback, DownloadProgress } from "../ipc";

// Keep simultaneous transfers independent. A completion must not erase the
// progress of the other files, and a late poll must not revive a finished row.
export function updateTransfers(
  current: DownloadFeedback[],
  event: DownloadFeedback,
) {
  const running = current.filter(
    (item) => item.state === "downloading" && item.id !== event.id,
  );
  if (event.state === "downloading") return [event, ...running];
  return [...running, event];
}
export function updateProgress(
  current: DownloadFeedback[],
  progress: DownloadProgress[],
) {
  if (!progress.length) return current;
  return current.map((item) => {
    const value =
      item.state === "downloading" && progress.find((p) => p.id === item.id);
    return value ? { ...item, progress: value } : item;
  });
}

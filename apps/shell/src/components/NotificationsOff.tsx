import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { desktop, ipc, type NotificationPermission } from "../ipc";
import { useI18n } from "../i18n/context";
import { Notice } from "./ui";

/** The notice itself; nothing unless macOS has MoodBuro's notifications off. */
export function NotificationsOffNotice({
  permission,
  failed,
  onOpen,
}: {
  permission: NotificationPermission;
  /** System Settings could not be opened. */
  failed: boolean;
  onOpen: () => void;
}) {
  const { t } = useI18n();
  if (permission !== "off") return null;
  return (
    <Notice tone={failed ? "error" : "info"}>
      {t.inbox.notificationsOff}{" "}
      <button type="button" className="button small" onClick={onOpen}>
        {t.inbox.openSystemSettings}
      </button>
    </Notice>
  );
}

/**
 * Says when macOS has MoodBuro's notifications turned off, with a way to System
 * Settings. Rust asks macOS again whenever the window becomes active.
 */
export function NotificationsOff() {
  const [permission, setPermission] =
    useState<NotificationPermission>("unknown");
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true;
    void ipc
      .notificationPermission()
      .then((value) => live && setPermission(value))
      .catch(() => undefined);
    const stop = desktop
      ? listen<NotificationPermission>("notifications://permission", (e) =>
          setPermission(e.payload),
        )
      : null;
    return () => {
      live = false;
      void stop?.then((unlisten) => unlisten());
    };
  }, []);
  return (
    <NotificationsOffNotice
      permission={permission}
      failed={failed}
      onOpen={() => {
        setFailed(false);
        ipc.openNotificationSettings().catch(() => setFailed(true));
      }}
    />
  );
}

/** Settings categories, in sidebar order. Kept apart so the app can name them without
 * loading the Settings view itself. */
export const settingsSections = [
  "general",
  "files",
  "notifications",
  "assistant",
  "inspcal",
  "organisations",
] as const;
export type SettingsSection = (typeof settingsSections)[number];

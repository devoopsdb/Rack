import { call } from "./client";
import type { SettingsSnapshot } from "./types";

export function getSettings(): Promise<SettingsSnapshot> {
  return call<SettingsSnapshot>("get_settings");
}

export function setLanguage(language: string): Promise<SettingsSnapshot> {
  return call<SettingsSnapshot>("set_language", { language });
}

export function backupDatabase(): Promise<string> {
  return call<string>("backup_database");
}

import { logger } from "../logger";

// localStorage throws when storage is blocked (some private modes, policies).
// Settings then live for the session only, which is fine.

export function readSetting(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch (error) {
    logger.warn("setting read failed", { key, error });
    return null;
  }
}

export function writeSetting(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch (error) {
    logger.warn("setting write failed", { key, error });
  }
}

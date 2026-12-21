/**
 * The one logger of the web app; the only place that writes to the console.
 * Log events, not sentences: a short lowercase message plus fields, for
 * example `logger.error("catalog load failed", { language, error })`.
 * Never log secrets or personal data.
 */
type Level = "debug" | "info" | "warn" | "error";
type Fields = Record<string, unknown>;

const RANK: Record<Level, number> = { debug: 0, info: 1, warn: 2, error: 3 };
const MIN_LEVEL: Level = import.meta.env.DEV ? "debug" : "warn";

function write(level: Level, message: string, fields?: Fields): void {
  if (RANK[level] < RANK[MIN_LEVEL]) return;
  if (fields) console[level](message, fields);
  else console[level](message);
}

export const logger = {
  debug: (message: string, fields?: Fields) => {
    write("debug", message, fields);
  },
  info: (message: string, fields?: Fields) => {
    write("info", message, fields);
  },
  warn: (message: string, fields?: Fields) => {
    write("warn", message, fields);
  },
  error: (message: string, fields?: Fields) => {
    write("error", message, fields);
  },
};

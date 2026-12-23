/**
 * The one logger of the web app; the only place that writes to the console.
 * Log events, not sentences: a short lowercase message plus fields, for
 * example `logger.error("catalog load failed", { language, error })`.
 * Never log secrets or personal data.
 */
type Level = "warn" | "error";
type Fields = Record<string, unknown>;

function write(level: Level, message: string, fields?: Fields): void {
  if (fields) console[level](message, fields);
  else console[level](message);
}

export const logger = {
  warn: (message: string, fields?: Fields) => {
    write("warn", message, fields);
  },
  error: (message: string, fields?: Fields) => {
    write("error", message, fields);
  },
};

import {
  test as base,
  expect,
  type ConsoleMessage,
  type Page,
  type Request,
} from "@playwright/test";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import it from "../web/src/app/i18n/messages/it.json" with { type: "json" };
import { serveMap } from "./map.ts";

export { en, expect, it };

const ERROR_TITLE = new RegExp(`${en.errors.title}|${it.errors.title}`);
/** What `LanguageProvider` logs for a text with a missing value. */
const BROKEN_TEXT = "message format failed";
/** A request the browser gave up because the page was left, also as logged. */
const CANCELLED = /ERR_ABORTED|NS_BINDING_ABORTED/;

/** A stack's first frames: enough to find the code, short enough to read. */
function short(text: string) {
  const lines = text.split("\n");
  return lines.length > 8 ? [...lines.slice(0, 8), "..."].join("\n") : text;
}

/** An error logged with its arguments, Error objects with their stack. */
async function describe(message: ConsoleMessage) {
  const args = await Promise.all(
    message.args().map((arg) =>
      arg
        .evaluate((value) => {
          const text = (error: Error) => `${error}\n${error.stack ?? ""}`;
          if (value instanceof Error) return text(value);
          if (value && typeof value === "object") {
            const errors = Object.values(value).filter(
              (field) => field instanceof Error,
            );
            if (errors.length > 0) return errors.map(text).join("\n");
            return JSON.stringify(value);
          }
          return String(value);
        })
        .catch(() => ""),
    ),
  );
  return short(args.join(" ").trim() || message.text());
}

/** Notes what goes wrong on the page, whatever step the walk is at. */
function watch(page: Page, origin: string, lines: string[]) {
  const pending: Promise<void>[] = [];
  // Only the app's own answers count, not those of the map host.
  const own = (request: Request) => {
    const { origin: from, pathname } = new URL(request.url());
    return from === origin ? `${request.method()} ${pathname}` : undefined;
  };
  page.on("pageerror", (error) => {
    lines.push(`uncaught exception: ${short(error.stack ?? error.message)}`);
  });
  page.on("console", (message) => {
    const text = message.text();
    // Chromium logs failed requests too; those are noted below.
    const isError =
      message.type() === "error" && !text.startsWith("Failed to load resource");
    if (!isError && !text.startsWith(BROKEN_TEXT)) return;
    pending.push(
      describe(message).then((described) => {
        if (CANCELLED.test(described)) return;
        lines.push(`console ${message.type()} at ${page.url()}: ${described}`);
      }),
    );
  });
  page.on("response", (response) => {
    const asked = own(response.request());
    if (asked && response.status() >= 400)
      lines.push(`${response.status()} ${asked}`);
  });
  page.on("requestfailed", (request) => {
    const asked = own(request);
    const why = request.failure()?.errorText ?? "";
    if (asked && !CANCELLED.test(why)) lines.push(`no answer ${asked}: ${why}`);
  });
  return () => Promise.all(pending);
}

/**
 * Every walk watches its page. It fails on an uncaught exception, a console
 * error, a text that could not be formatted, a request to the app that is
 * refused, fails or loses its connection, and the app's error screen.
 */
export const test = base.extend<{ expected: RegExp[]; watched: void }>({
  /**
   * Refusals the walk's steps are meant to get, as `404 GET /api/...`. Never
   * a list of two: Playwright takes that for a value and its options.
   */
  expected: [[], { option: true }],
  watched: [
    async ({ page, baseURL, expected }, use) => {
      const lines: string[] = [];
      const settled = watch(page, new URL(baseURL!).origin, lines);
      await serveMap(page.context());
      await use();
      if (await page.getByRole("heading", { name: ERROR_TITLE }).count())
        lines.push(`error screen at ${page.url()}`);
      await settled();
      const wrong = lines.filter(
        (line) => !expected.some((refusal) => refusal.test(line)),
      );
      expect(wrong, "what the walk saw").toEqual([]);
    },
    { auto: true },
  ],
});

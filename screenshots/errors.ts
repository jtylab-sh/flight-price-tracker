// What a picture alone would not show as broken: the app's own error screen
// (it has a level-one heading like any page) and errors in the console.
import type { Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import { CATALOGS } from "./trip.ts";

const MAP = "https://tiles.openfreemap.org/";

/**
 * Keeps every console error and uncaught error of the page, with the
 * address it came from. Not the map host's: when it is out of reach the
 * globe keeps its disc, and the capture says so without failing.
 */
export function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (message) => {
    const { url } = message.location();
    if (message.type() === "error" && !url.startsWith(MAP))
      errors.push(`${message.text()} (${url})`);
  });
  page.on("pageerror", (error) => errors.push(error.message));
  return errors;
}

/** Fails on the errors seen so far, except the `expected` ones, and forgets them. */
export function failOnErrors(
  errors: string[],
  where: string,
  expected?: RegExp,
) {
  const unexpected = errors.splice(0).filter((error) => !expected?.test(error));
  if (unexpected.length > 0)
    throw new Error(`${where}: errors in the page: ${unexpected.join("; ")}`);
}

export async function failOnErrorScreen(
  page: Page,
  language: Language,
  where: string,
) {
  const name = CATALOGS[language].errors.title;
  if ((await page.getByRole("heading", { name, exact: true }).count()) > 0)
    throw new Error(`${where}: the app shows its error screen`);
}

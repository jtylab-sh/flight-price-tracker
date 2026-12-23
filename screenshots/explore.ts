// What the Explore shots do.
import type { Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import { CATALOGS } from "./trip.ts";

/** Chooses the cheapest destination, which shows its fare and the button. */
export async function chooseDestination(page: Page, language: Language) {
  await page
    .locator('li[id^="destination-"]')
    .first()
    .getByRole("button")
    .click();
  await page
    .getByRole("link", { name: CATALOGS[language].explore.track })
    .waitFor();
  // The pointer would light up the row it ends on.
  await page.mouse.move(0, 0);
}

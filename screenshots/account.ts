import type { Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import { CATALOGS } from "./trip.ts";

// Lives only in the throwaway database of one CI run.
const ACCOUNT = { username: "demo", password: "screenshots-demo-password" }; // betterleaks:allow

const text = en.auth;

/** Creates the admin through the setup page, which also signs it in. */
export async function createAdmin(page: Page, setupCode: string) {
  await page.goto("/setup");
  await page.getByLabel(text.setupCode, { exact: true }).fill(setupCode);
  await page.getByLabel(text.username, { exact: true }).fill(ACCOUNT.username);
  await page.getByLabel(text.password, { exact: true }).fill(ACCOUNT.password);
  await page
    .getByLabel(text.repeatPassword, { exact: true })
    .fill(ACCOUNT.password);
  await page.getByRole("button", { name: text.createAccount }).click();
  await page.waitForURL("**/trips");
}

export async function signIn(page: Page) {
  await page.goto("/sign-in");
  await page.getByLabel(text.username, { exact: true }).fill(ACCOUNT.username);
  await page.getByLabel(text.password, { exact: true }).fill(ACCOUNT.password);
  await page.getByRole("button", { name: text.signIn, exact: true }).click();
  await page.waitForURL("**/trips");
}

/**
 * Blocks easyJet (some of the fake Travelpayouts' days) and Wizz Air (none
 * of the fakes' flights) through the search box, before the trip is added.
 */
export async function blockAirlines(page: Page) {
  const airlines = en.airlines;
  await page.goto("/settings");
  const box = page.getByLabel(airlines.search, { exact: true });
  // The airline list downloads when the box is first used.
  const listed = page.waitForResponse((response) =>
    response.url().endsWith("/api/airlines"),
  );
  await box.focus();
  await listed;
  const chips = page.getByRole("list", { name: airlines.list, exact: true });
  for (const [name, code] of [
    ["easyJet", "U2"],
    ["Wizz Air", "W6"],
  ] as const) {
    await box.fill(name);
    const match = `${name} (${code})`;
    await page.getByRole("button", { name: match, exact: true }).click();
    await chips.getByText(name, { exact: true }).waitFor();
  }
}

/** Types "wizz" in the airline search, so the picture shows the matches. */
export async function searchAirline(page: Page, language: Language) {
  const airlines = CATALOGS[language].airlines;
  await page.getByLabel(airlines.search, { exact: true }).fill("wizz");
  const name = { name: airlines.matchList, exact: true };
  await page.getByRole("list", name).waitFor();
}

/** Saves one notification URL, so Settings shows the masked list. */
export async function saveNotificationUrl(page: Page) {
  const notifications = en.notifications;
  await page.goto("/settings");
  await page
    .getByLabel(notifications.urls, { exact: true })
    .fill("ntfy://ntfy.example.com/flights");
  await page.getByRole("button", { name: notifications.save }).click();
  await page
    .getByRole("status")
    .filter({ hasText: notifications.saved })
    .waitFor();
}

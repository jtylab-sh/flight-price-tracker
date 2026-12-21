import type { Page } from "playwright";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };

// Lives only in the throwaway database of one CI run.
const ACCOUNT = { username: "demo", password: "screenshots-demo-password" };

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
  await page.getByRole("button", { name: text.signIn }).click();
  await page.waitForURL("**/trips");
}

import type { Page } from "@playwright/test";
import { SIGNED_OUT, test } from "./guests.ts";
import {
  announced,
  arrive,
  choose,
  navigate,
  pressOnce,
  typeSlowly,
  useEverything,
} from "./hands.ts";
import { en, expect, it } from "./watch.ts";

const { airlines, notifications } = en;

// Walks run side by side on one account, so each blocks its own airline.
const AIRLINES: Record<string, [name: string, code: string]> = {
  "firefox-desktop": ["Wizz Air", "W6"],
  "firefox-phone": ["easyJet", "U2"],
  "chromium-desktop": ["Vueling", "VY"],
  "chromium-phone": ["Lufthansa", "LH"],
};

async function blockAndUnblock(page: Page, name: string, code: string) {
  await page.getByLabel(airlines.search, { exact: true }).click();
  await announced(
    page,
    () => typeSlowly(page, name.slice(0, 2)),
    /airlines? match/,
  );
  await typeSlowly(page, name.slice(2));
  await page
    .getByRole("button", { name: `${name} (${code})`, exact: true })
    .click();
  const remove = page.getByRole("button", { name: `Remove ${name}` });
  await remove.click();
  await remove.waitFor({ state: "hidden" });
}

test("settings, both themes and languages", async ({ page }) => {
  await page.goto("/trips");
  await navigate(page, en, "settings");
  await useEverything(page, {
    fields: [
      notifications.urls,
      airlines.search,
      en.passkeys.name,
      en.apiKeys.name,
    ],
    boxes: [notifications.defaults, airlines.lists, en.apiKeys.kind],
    selects: [en.theme.label, en.language.label],
  });
  await blockAndUnblock(page, ...AIRLINES[test.info().project.name]!);

  // The top bar's switch, both ways, then Settings' own choices.
  for (const _ of [1, 2]) {
    await page.locator("header").getByRole("button").click();
  }
  await choose(page, en.theme.label, en.theme.dark);
  await choose(page, en.language.label, it.language.it);
  await arrive(page, "/settings", it.settings.title);
  await choose(page, it.theme.label, it.theme.system);
  await choose(page, it.language.label, en.language.en);
  await arrive(page, "/settings", en.settings.title);
});

test.describe("someone who is not the admin", () => {
  test.use({
    storageState: SIGNED_OUT,
    // The part whose code does not come, then its answer.
    expected: [/PasskeysSection|section failed|^400 GET .*\/passkeys$/],
  });

  test("has their own settings, also when a part does not load", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    await page.goto("/settings/people");
    await arrive(page, "/settings", en.settings.title);

    const save = page.getByRole("button", { name: notifications.save });
    await save.click();
    await page.getByText(notifications.required).waitFor();
    const address = page.getByLabel(notifications.urls, { exact: true });
    await address.click();
    await typeSlowly(page, "ntfy://127.0.0.1/walk");
    await expect(address).toHaveValue("ntfy://127.0.0.1/walk");
    await pressOnce(save, "top");
    await page.getByText(notifications.saved, { exact: true }).waitFor();
    // The button goes with the addresses, and the focus not to the page's top.
    const removeAll = { name: notifications.remove, exact: true };
    await page.getByRole("button", removeAll).click();
    await page.getByRole("alertdialog").getByRole("button", removeAll).click();
    await expect(
      page.getByRole("heading", { name: notifications.title, exact: true }),
    ).toBeFocused();

    const code = /\/assets\/PasskeysSection.*\.js$/;
    await page.route(code, (route) => route.abort());
    await page.reload();
    await page.getByText(en.errors.loadError).waitFor();
    await page.unroute(code);
    const passkeys = "**/api/me/passkeys";
    await page.route(passkeys, (route) => route.fulfill({ status: 400 }));
    await page.getByRole("button", { name: en.errors.reload }).click();
    const retry = page.getByRole("button", { name: en.passkeys.retry });
    await retry.focus();
    await page.unroute(passkeys);
    await page.keyboard.press("Enter");
    await expect(page.locator("main")).toBeFocused();
    await page.getByLabel(en.passkeys.name, { exact: true }).waitFor();
    await page.getByRole("button", { name: en.auth.signOut }).click();
    await arrive(page, "/sign-in", en.auth.signInTitle);
  });
});

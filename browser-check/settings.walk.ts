import type { Page } from "@playwright/test";
import {
  arrive,
  choose,
  navigate,
  typeSlowly,
  useEverything,
} from "./hands.ts";
import { en, it, test } from "./watch.ts";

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
  await typeSlowly(page, name.slice(0, 2));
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
    fields: [notifications.urls, airlines.search],
    boxes: [notifications.defaults, airlines.lists],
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

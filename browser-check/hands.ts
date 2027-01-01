// What a person does with a page, for the walks: keys one at a time, lists
// opened and closed, boxes ticked.
import type { Locator, Page } from "@playwright/test";
import { en, expect, it } from "./watch.ts";

/** Typing speed of a person, and the pause after a few keys. */
const KEY_DELAY = 120;
const PAUSE = 400;

/** Types `text` into the focused field one key at a time, then pauses. */
export async function typeSlowly(page: Page, text: string) {
  await page.keyboard.type(text, { delay: KEY_DELAY });
  await page.waitForTimeout(PAUSE);
}

/** Moves through the open list with the arrow keys. */
export async function arrowAround(page: Page) {
  await page.getByRole("listbox").waitFor();
  for (const key of ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"]) {
    await page.keyboard.press(key);
    await page.waitForTimeout(KEY_DELAY);
  }
}

/** Closes the open list with Escape, and makes sure it is gone. */
export async function escapeList(page: Page) {
  await page.getByRole("listbox").waitFor();
  await page.keyboard.press("Escape");
  await page.getByRole("listbox").waitFor({ state: "hidden" });
}

/**
 * Waits for a page by its address and its own heading: the page being left
 * has a heading too, and stays until the next one's code has arrived. The
 * browser's tab and history name the page by the same heading.
 */
export async function arrive(
  page: Page,
  path: string | RegExp,
  heading: string,
) {
  await page.waitForURL(({ pathname }) =>
    typeof path === "string" ? pathname === path : path.test(pathname),
  );
  await page
    .getByRole("heading", { level: 1, name: heading, exact: true })
    .waitFor();
  await expect(page).toHaveTitle(`${heading} · ${en.app.name}`);
}

/** Goes to a page through the navigation, as a person does. */
export async function navigate(
  page: Page,
  text: typeof en,
  to: "trips" | "explore" | "settings",
) {
  await page
    .getByRole("navigation")
    .getByRole("link", { name: text.nav[to], exact: true })
    .click();
  await arrive(page, `/${to}`, text[to].title);
}

/**
 * Presses "Sign out" in Settings once every part of the page is there: it is
 * the last thing on the page, and a part that arrives pushes it away from
 * under the press.
 */
export async function pressSignOut(page: Page) {
  // In either language, which another walk may be switching.
  const name = new RegExp(`^(${en.auth.signOut}|${it.auth.signOut})$`);
  const button = page.getByRole("button", { name });
  await button.waitFor();
  await expect(page.locator('main [class*="skeleton"]')).toHaveCount(0);
  await button.click();
}

/**
 * One press near an edge of the button, as slow as a person's. It misses a
 * button that moves away from under it, as when an error above it goes: up,
 * or down where a longer hint takes the error's place.
 */
export async function pressOnce(
  button: Locator,
  edge: "top" | "bottom" = "bottom",
) {
  await button.scrollIntoViewIfNeeded();
  const box = await button.boundingBox();
  const y = edge === "top" ? 3 : box!.height - 3;
  const position = { x: box!.width / 2, y };
  await button.click({ position, delay: 100 });
}

/** The one place the app speaks from (`ui/Status`), outside its root. */
export const SPEAKER = "body > [role=log]";

/**
 * Does `step`, then waits for `text` among the words added since to the place
 * the app speaks from: what an earlier step said may still be there.
 */
export async function announced(
  page: Page,
  step: () => Promise<void>,
  text: string | RegExp,
) {
  const said = await page.locator(SPEAKER).evaluateHandle((speaker) => {
    const said: string[] = [];
    new MutationObserver((changes) => {
      for (const { addedNodes } of changes)
        for (const line of addedNodes) said.push(line.textContent ?? "");
    }).observe(speaker, { childList: true });
    return said;
  });
  await step();
  await expect
    .poll(async () => (await said.jsonValue()).join("\n"))
    .toMatch(text);
}

/** `words` where they are read: for a while they are also in `SPEAKER`. */
export const inPage = (page: Page, words: string) =>
  page.locator("#root").getByText(words, { exact: true });

/** Requests to `url` that wait, once `came` has noted one, for `release`. */
export class Held {
  readonly #url: string | RegExp;
  #here = false;
  release = () => {};
  readonly released = new Promise<void>((resolve) => (this.release = resolve));

  constructor(url: string | RegExp) {
    this.#url = url;
  }

  came() {
    this.#here = true;
  }

  /**
   * Waits for a request. Its time starts here, not when the hold was set, as
   * that of `waitForRequest` would.
   */
  get asked() {
    const message = `waited for a request to ${this.#url}`;
    return expect
      .poll(() => this.#here, { message, intervals: [50], timeout: 30_000 })
      .toBe(true);
  }
}

/**
 * Holds the requests to `url` until `release`: what a step does before the
 * answer never depends on how fast the server is. `asked` waits for one.
 */
export async function hold(page: Page, url: string | RegExp) {
  const held = new Held(url);
  await page.route(url, async (route) => {
    held.came();
    await held.released;
    await route.fallback();
  });
  return held;
}

/** Comes back to the tab, which makes the app read again what is on screen. */
export async function comeBack(page: Page) {
  await page.evaluate(() => {
    document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
  });
}

/** A select. Its name is its value, then its label. */
export const selectOf = (page: Page, label: string) =>
  page.getByRole("button", { name: new RegExp(`${label}$`) });

/**
 * Opens a select and picks an option, by its name or its place in the list.
 * Playwright scrolls the page itself when it tries a click again, as while
 * the list still opens. A walk that checks where the page is passes "none";
 * the select and the option must then be in view.
 */
export async function choose(
  page: Page,
  label: string,
  option: string | number,
  scroll: "auto" | "none" = "auto",
) {
  await selectOf(page, label).click({ scroll });
  await (
    typeof option === "number"
      ? page.getByRole("option").nth(option)
      : page.getByRole("option", { name: option, exact: true })
  ).click({ scroll });
}

/** What a page must have for `useEverything`, by the labels people see. */
interface Controls {
  /** Text fields, number fields and search boxes. */
  fields: string[];
  /** Groups of checkboxes. */
  boxes: string[];
  selects: string[];
}

const EDITABLE = ":not([readonly], [disabled])";
const FIELDS = `main input:not([type=checkbox], [type=radio], [type=hidden], [type=file])${EDITABLE}, main textarea${EDITABLE}`;
const BOXES = "main fieldset:has(input[type=checkbox]):not(:has(fieldset))";
const SELECTS = "main button[aria-haspopup=listbox]";

/**
 * Uses every control in sight in the page's main area, then puts each back
 * as it was: types into every field, ticks a box of every group, opens and
 * walks every select. Waits for the controls named in `must` first, and
 * fails without them, so it never passes on a page that has not loaded or
 * is another one. Dates are left to the walks that know their format.
 */
export async function useEverything(page: Page, must: Controls) {
  const main = page.locator("main");
  for (const name of must.fields)
    await expect(main.getByLabel(name, { exact: true })).toBeEditable();
  for (const name of must.boxes)
    await main.getByRole("group", { name, exact: true }).waitFor();
  for (const name of must.selects) await selectOf(page, name).waitFor();
  for (const [selector, hands] of [
    [FIELDS, typeAndPutBack],
    [BOXES, tickAndPutBack],
    [SELECTS, openAndClose],
  ] as const) {
    const controls = page.locator(selector).filter({ visible: true });
    const count = await controls.count();
    for (let index = 0; index < count; index++) {
      await hands(controls.nth(index));
    }
  }
}

async function typeAndPutBack(field: Locator) {
  const page = field.page();
  const before = await field.inputValue();
  const isCombobox = (await field.getAttribute("role")) === "combobox";
  const isNumber = /numeric|decimal/.test(
    (await field.getAttribute("inputmode")) ?? "",
  );
  await field.click();
  if (isNumber) await page.keyboard.press("ControlOrMeta+a");
  else await page.keyboard.press("End");
  // A few keys, then more: search boxes change their matches as keys land.
  for (const keys of isNumber ? ["1", "2"] : ["ro", "m"])
    await typeSlowly(page, keys);
  await expect(field).toHaveValue(isNumber ? "12" : `${before}rom`);
  if (isCombobox) {
    await arrowAround(page);
    await escapeList(page);
  }
  await field.fill(before);
}

async function tickAndPutBack(group: Locator) {
  const box = group.getByRole("checkbox").first();
  const before = await box.isChecked();
  for (const ticked of [!before, before]) {
    // The label is what people click; the box itself is drawn over.
    await group.locator("label").first().click();
    await expect(box).toBeChecked({ checked: ticked });
    // Held while the change is saved, where ticking saves.
    await expect(box).not.toHaveAttribute("aria-disabled", "true");
  }
}

async function openAndClose(select: Locator) {
  const page = select.page();
  await select.click();
  await arrowAround(page);
  await escapeList(page);
}

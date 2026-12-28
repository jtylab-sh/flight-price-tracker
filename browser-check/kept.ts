import type { Page } from "@playwright/test";
import { en, expect } from "./watch.ts";

// A page the browser keeps whole while another site is open. The browsers of
// the walks keep none, so these tell the page what a browser that does would.
export const tell = (page: Page, event: "pagehide" | "pageshow") =>
  page.evaluate((name) => {
    dispatchEvent(new PageTransitionEvent(name, { persisted: true }));
  }, event);

/**
 * A modal dialog fills the screen, and its tab says nothing of the trip. What
 * is under one is out of reach for keyboard and screen reader.
 */
export async function isCovered(page: Page) {
  const cover = page.locator("dialog:modal");
  await expect(cover).toBeVisible();
  expect(await cover.boundingBox()).toEqual({
    x: 0,
    y: 0,
    ...page.viewportSize(),
  });
  await expect(page).toHaveTitle(en.app.name);
}

/**
 * Firefox drops what a page posts to itself once it is left, and React plans
 * its work that way.
 */
export const dropMessages = (page: Page) =>
  page.addInitScript(() => {
    let isAway = false;
    addEventListener("pagehide", () => (isAway = true));
    addEventListener("pageshow", () => (isAway = false));
    const post = Reflect.get(MessagePort.prototype, "postMessage") as (
      message: unknown,
    ) => void;
    MessagePort.prototype.postMessage = function (message: unknown) {
      if (!isAway) post.call(this, message);
    };
  });

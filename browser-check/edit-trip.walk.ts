import { LISBON_PORTO } from "../scripts/demo.ts";
import { arrive, useEverything } from "./hands.ts";
import { en, test } from "./watch.ts";

const form = en.tripForm;

test("edit a trip that comes back from another city", async ({ page }) => {
  await page.goto("/trips");
  await page
    .getByRole("link", { name: LISBON_PORTO.name, exact: true })
    .click();
  await arrive(page, /^\/trips\/\d+$/, LISBON_PORTO.name);
  await page.getByRole("link", { name: en.trip.edit, exact: true }).click();
  await arrive(page, /^\/trips\/\d+\/edit$/, form.editTitle);
  await page.locator("summary", { hasText: en.filters.title }).click();
  await useEverything(page, {
    fields: [
      form.origins,
      form.destinations,
      form.returnOrigins,
      form.returnDestinations,
      form.minDays,
      form.maxDays,
      en.filters.travel,
      en.filters.passengers,
      form.name,
    ],
    boxes: [en.filters.leaveOn, en.filters.backOn, form.notify],
    selects: [en.filters.stops, form.interval, form.sources],
  });
  await page.getByRole("button", { name: form.save }).click();
  await arrive(page, /^\/trips\/\d+$/, LISBON_PORTO.name);
});

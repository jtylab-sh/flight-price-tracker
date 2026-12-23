import { LISBON_PORTO, MADEIRA } from "../scripts/demo.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, hold, useEverything } from "./hands.ts";
import { en, expect } from "./watch.ts";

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

test.describe("on an account of its own", () => {
  test.use({ storageState: SIGNED_OUT });

  test("edit a trip that changed elsewhere since it was opened", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    const added = await page.request.post("/api/trips", { data: MADEIRA });
    const { trip } = (await added.json()) as { trip: { id: number } };
    const address = `/api/trips/${trip.id}`;
    // Paused, so that its page does not read it again by itself.
    await page.request.patch(address, { data: { paused: true } });
    await page.goto(`/trips/${trip.id}`);
    const edit = page.getByRole("link", { name: en.trip.edit, exact: true });
    await edit.waitFor();

    const elsewhere = await page.request.patch(address, {
      data: { name: "Changed elsewhere" },
    });
    expect(elsewhere.ok()).toBe(true);
    const read = await hold(page, `**${address}`);
    await edit.click();
    await arrive(page, /\/edit$/, form.editTitle);
    await read.asked;
    const name = page.getByLabel(form.name, { exact: true });
    await expect(name).toHaveCount(0);
    read.release();
    await expect(name).toHaveValue("Changed elsewhere");
    await page.getByRole("button", { name: form.save }).click();
    await arrive(page, /^\/trips\/\d+$/, "Changed elsewhere");
  });
});

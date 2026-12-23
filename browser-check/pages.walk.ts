import { MADEIRA } from "../scripts/demo.ts";
import { arrive, navigate } from "./hands.ts";
import { it, test } from "./watch.ts";

// The other walks are in English; this one passes by every page in Italian.
test.use({
  locale: "it-IT",
  expected: [/^404 GET \/api\/trips\/999999$/],
});

const { filters, tripForm } = it;

test("every page in Italian, and addresses that lead nowhere", async ({
  page,
}) => {
  await page.goto("/");
  await arrive(page, "/trips", it.trips.title);
  await page.getByRole("link", { name: MADEIRA.name, exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, MADEIRA.name);
  await page.getByRole("link", { name: it.trip.edit, exact: true }).click();
  await arrive(page, /^\/trips\/\d+\/edit$/, tripForm.editTitle);
  await page.getByRole("combobox", { name: tripForm.origins }).waitFor();

  // Each with what it shows once the server has answered.
  await navigate(page, it, "explore");
  await page.locator("section[aria-busy=false]").waitFor();
  await navigate(page, it, "settings");
  await page.getByLabel(it.airlines.search, { exact: true }).waitFor();
  await page.getByRole("link", { name: it.people.manage, exact: true }).click();
  await arrive(page, "/settings/people", it.people.title);
  await page.getByRole("list", { name: it.people.users }).waitFor();
  await navigate(page, it, "trips");
  await page.getByRole("link", { name: it.trips.add, exact: true }).click();
  await arrive(page, "/trips/new", tripForm.addTitle);
  await page.locator("summary", { hasText: filters.title }).click();

  await page.goto("/no-such-page");
  await arrive(page, "/no-such-page", it.errors.notFoundTitle);
  await page.goto("/trips/999999");
  await arrive(page, "/trips/999999", it.trip.notFoundTitle);

  // Someone who was signed in: the trips are asked for before the server
  // has said who it is, whose answer waits for that here.
  const trips = page.waitForRequest("**/api/trips");
  await page.route("**/api/auth/status", async (route) => {
    await trips;
    await route.continue();
  });
  await page.goto("/");
  await arrive(page, "/trips", it.trips.title);
});

// The check that a one-way and an open jaw made through Add trip show the
// right legs (the roadmap's "done when" of v0.5), and the trips the
// `all-types` shots need.
import type { Page } from "playwright";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import { LISBON, LISBON_PORTO, TOKYO_OSAKA } from "../scripts/demo.ts";
import { addTrip, waitForCheck, type SavedTrip } from "./trip.ts";

const text = en.trip;

function expect(what: string, actual: unknown, expected: unknown) {
  if (JSON.stringify(actual) !== JSON.stringify(expected))
    throw new Error(
      `${what}: ${JSON.stringify(actual)}, expected ${JSON.stringify(expected)}`,
    );
}

/** The ways the trip page's best price shows, as "Outbound: BGY to LIS". */
async function shownLegs(page: Page, id: number) {
  await page.goto(`/trips/${id}`);
  const best = page.getByRole("region", { name: text.bestNow, exact: true });
  await best.waitFor();
  const terms = await best.getByRole("term").allInnerTexts();
  const details = await best.getByRole("definition").allInnerTexts();
  return terms.map((term, index) => `${term.trim()}: ${details[index] ?? ""}`);
}

/** The one-way: one ticket, no way back, on the API and on its page. */
async function checkOneWay(page: Page, trip: SavedTrip) {
  const best = trip.best;
  expect("one-way type and stay", [trip.tripType, trip.minStayDays], [
    "one_way",
    null,
  ]);
  expect("one-way way back", [best?.returnDate, best?.returnTicket], [
    null,
    null,
  ]);
  const legs = await shownLegs(page, trip.id);
  const back = legs.some((leg) => leg.startsWith(text.return));
  if (back) throw new Error(`The one-way shows a way back: ${legs.join("; ")}`);
  console.log(`one-way trip ${trip.id}: ${legs.join("; ")}`);
}

/** The open jaw: back from Porto to Milan, two tickets with a link each. */
async function checkOpenJaw(page: Page, trip: SavedTrip) {
  const best = trip.best;
  expect("open jaw type and way back", [trip.tripType, trip.returnOrigins], [
    "open_jaw",
    LISBON_PORTO.returnOrigins,
  ]);
  expect("open jaw best way back", best?.returnOrigin, "OPO");
  if (!best?.returnTicket) throw new Error("The open jaw is not two tickets");
  const legs = await shownLegs(page, trip.id);
  const back = `${text.return}: OPO to ${best.returnDestination ?? ""}`;
  if (!legs.some((leg) => leg.startsWith(back)))
    throw new Error(`The open jaw shows ${legs.join("; ")}, not ${back}`);
  for (const name of [text.bookOut, text.bookBack]) {
    const label = new RegExp(`^${name.replace(", {price}", "")}, `);
    await page.getByRole("link", { name: label }).first().waitFor();
  }
  console.log(`open jaw trip ${trip.id}: ${legs.join("; ")}`);
}

/**
 * Adds the one-way (id 2), the open jaw (3) and the open jaw that finds
 * only its way out (4) through Add trip, waits for their first checks and
 * checks what the first two show. Returns their ids.
 */
export async function addTripTypes(page: Page) {
  const oneWay = await addTrip(page, LISBON);
  const openJaw = await addTrip(page, LISBON_PORTO);
  const outOnly = await addTrip(page, TOKYO_OSAKA);
  await checkOneWay(page, await waitForCheck(page, oneWay));
  await checkOpenJaw(page, await waitForCheck(page, openJaw));
  const tokyo = await waitForCheck(page, outOnly, false);
  expect("Tokyo best price", tokyo.best, null);
  await page.goto(`/trips/${outOnly}`);
  await page
    .getByRole("heading", { name: text.noPrices.out.title, exact: true })
    .waitFor();
  console.log(`one-legged trip ${outOnly}: ${text.noPrices.out.title}`);
  return [oneWay, openJaw, outOnly];
}

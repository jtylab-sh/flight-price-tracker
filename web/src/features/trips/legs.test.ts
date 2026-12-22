import { describe, expect, it } from "vitest";
import { optionLegs, tickets, wayStops } from "./legs";
import type { PriceOption } from "./trips";

const roundTrip: PriceOption = {
  origin: "MXP",
  destination: "FNC",
  departureDate: "2027-02-04",
  returnDate: "2027-02-09",
  returnOrigin: "FNC",
  returnDestination: "MXP",
  price: { amount: 11900, currency: "EUR" },
  airline: "TP",
  airlineName: "TAP Air Portugal",
  flightNumber: null,
  returnAirline: null,
  returnAirlineName: null,
  returnFlightNumber: null,
  returnTicket: null,
  stopsOut: 1,
  stopsBack: 0,
  durationOutMinutes: 375,
  durationBackMinutes: 225,
  bookingUrl: "https://example.com/book",
  source: "travelpayouts",
  observedAt: "2026-12-22T09:00:00Z",
};
const oneWay: PriceOption = {
  ...roundTrip,
  destination: "LIS",
  returnDate: null,
  returnOrigin: null,
  returnDestination: null,
  stopsBack: null,
  durationBackMinutes: null,
};
// Out to Lisbon, back from Porto: two tickets of 26 and 27 EUR.
const openJaw: PriceOption = {
  ...roundTrip,
  origin: "BGY",
  destination: "LIS",
  returnOrigin: "OPO",
  returnDestination: "BGY",
  price: { amount: 5300, currency: "EUR" },
  airline: "FR",
  airlineName: "Ryanair",
  returnAirline: "FR",
  returnAirlineName: "Ryanair",
  returnTicket: {
    price: { amount: 2700, currency: "EUR" },
    bookingUrl: "https://example.com/back",
  },
};

describe("optionLegs", () => {
  it("brings a round trip back between the same airports, the ticket's airline out", () => {
    expect(optionLegs(roundTrip)).toEqual({
      out: {
        from: "MXP",
        to: "FNC",
        stops: 1,
        minutes: 375,
        airline: "TAP Air Portugal",
      },
      back: { from: "FNC", to: "MXP", stops: 0, minutes: 225, airline: null },
    });
  });

  it("gives a one-way no way back", () => {
    expect(optionLegs(oneWay).back).toBeNull();
    expect(optionLegs(oneWay).out).toMatchObject({ from: "MXP", to: "LIS" });
  });

  it("brings an open jaw back from its own airport, with its own airline", () => {
    expect(optionLegs(openJaw).back).toEqual({
      from: "OPO",
      to: "BGY",
      stops: 0,
      minutes: 225,
      airline: "Ryanair",
    });
  });
});

describe("tickets", () => {
  it("splits a price of two tickets into each one's share and link", () => {
    expect(tickets(openJaw)).toEqual({
      out: {
        price: { amount: 2600, currency: "EUR" },
        bookingUrl: "https://example.com/book",
      },
      back: {
        price: { amount: 2700, currency: "EUR" },
        bookingUrl: "https://example.com/back",
      },
    });
  });

  it("is none when one ticket covers the trip", () => {
    expect(tickets(roundTrip)).toBeNull();
    expect(tickets(oneWay)).toBeNull();
  });
});

describe("wayStops", () => {
  const stops = (option: PriceOption) => wayStops(optionLegs(option));

  it("says each way's stops when they differ, the way back's too", () => {
    expect(stops(roundTrip)).toEqual([
      { way: "out", stops: 1 },
      { way: "back", stops: 0 },
    ]);
    expect(stops({ ...openJaw, stopsOut: 0, stopsBack: 1 })).toEqual([
      { way: "out", stops: 0 },
      { way: "back", stops: 1 },
    ]);
  });

  it("says them once when both ways have as many, or for a one-way", () => {
    expect(stops({ ...roundTrip, stopsOut: 0 })).toEqual([
      { way: "both", stops: 0 },
    ]);
    expect(stops(oneWay)).toEqual([{ way: "both", stops: 1 }]);
  });

  it("leaves out a way without a count", () => {
    expect(stops({ ...roundTrip, stopsBack: null })).toEqual([
      { way: "out", stops: 1 },
    ]);
    expect(stops({ ...roundTrip, stopsOut: null, stopsBack: null })).toEqual(
      [],
    );
  });
});

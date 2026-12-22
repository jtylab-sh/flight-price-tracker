import { describe, expect, it } from "vitest";
import {
  chartGeometry,
  linearScale,
  newLows,
  niceTicks,
  stepPath,
} from "./scale";

describe("linearScale", () => {
  it("maps the domain onto the range, also inverted", () => {
    const y = linearScale([0, 100], [150, 10]);
    expect(y(0)).toBe(150);
    expect(y(50)).toBe(80);
    expect(y(100)).toBe(10);
  });

  it("maps an empty domain to the start of the range", () => {
    expect(linearScale([5, 5], [44, 388])(5)).toBe(44);
  });
});

describe("niceTicks", () => {
  it("covers the values with round steps", () => {
    expect(niceTicks(8800, 13700)).toEqual([8000, 10000, 12000, 14000]);
    expect(niceTicks(68900, 81200)).toEqual([
      65000, 70000, 75000, 80000, 85000,
    ]);
  });

  it("never goes finer than the smallest step", () => {
    expect(niceTicks(8800, 8850, 4, 100)).toEqual([8800, 8900]);
  });

  it("spans one step when every value is the same", () => {
    expect(niceTicks(8800, 8800, 4, 100)).toEqual([8800, 8900]);
  });
});

describe("stepPath", () => {
  it("holds each value until the next, then runs to the end", () => {
    expect(
      stepPath(
        [
          [0, 50],
          [10, 40],
          [20, 45.25],
        ],
        30,
      ),
    ).toBe("M0 50H10V40H20V45.3H30");
  });

  it("is empty without points", () => {
    expect(stepPath([], 30)).toBe("");
  });
});

describe("newLows", () => {
  it("marks each point that beats every earlier one", () => {
    expect(newLows([134, 137, 131, 133, 97, 104, 88, 88])).toEqual([2, 4, 6]);
    expect(newLows([])).toEqual([]);
  });
});

describe("chartGeometry", () => {
  const box = {
    width: 400,
    height: 180,
    left: 40,
    right: 10,
    top: 10,
    bottom: 30,
  };

  it("puts the lowest tick on the bottom line and the first point on the left", () => {
    const geometry = chartGeometry(
      [
        { at: 0, amount: 13400 },
        { at: 1000, amount: 9700 },
        { at: 2000, amount: 8800 },
      ],
      box,
      100,
    );
    expect(geometry.ticks.map(({ value }) => value)).toEqual([
      8000, 10000, 12000, 14000,
    ]);
    expect(geometry.ticks[0]?.y).toBe(150);
    expect(geometry.ticks.at(-1)?.y).toBe(10);
    expect(geometry.line.startsWith("M40 ")).toBe(true);
    expect(geometry.lows.map(({ index }) => index)).toEqual([1, 2]);
    expect(geometry.area.endsWith("V150H40Z")).toBe(true);
  });

  it("draws a single check as a flat line", () => {
    const geometry = chartGeometry([{ at: 5, amount: 8800 }], box, 100);
    expect(geometry.line).toBe("M40 150H390");
    expect(geometry.lows).toEqual([]);
  });
});

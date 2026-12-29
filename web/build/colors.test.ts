import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const css = readFileSync("src/app/styles/colors.css", "utf8");

/** WCAG relative luminance of a role, light then dark. */
const luminance = (role: string) =>
  (css.split(`-color-${role}: `)[1] ?? "")
    .split(";", 1)
    .flatMap((value) => value.match(/[0-9a-f]{6}/g) ?? [])
    .map((hex) => {
      const [r = 0, g = 0, b = 0] = [0, 2, 4].map((at) => {
        const part = parseInt(hex.slice(at, at + 2), 16) / 255;
        return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    });

// Text roles and the backgrounds they sit on.
it.each([
  ["on-surface", "surface"],
  ["on-surface-variant", "surface"],
  ["on-surface-variant", "surface-container"],
  ["primary", "surface"],
  ["primary", "surface-container"],
  ["on-primary", "primary"],
  ["on-secondary-container", "secondary-container"],
])("%s on %s reaches AA (4.5:1) in both modes", (text, background) => {
  const backs = luminance(background);
  const ratios = luminance(text).map((one, mode) => {
    const [dark = 0, light = 0] = [one, backs[mode] ?? NaN].sort(
      (a, b) => a - b,
    );
    return (light + 0.05) / (dark + 0.05);
  });
  expect(ratios).toHaveLength(2);
  expect(Math.min(...ratios)).toBeGreaterThanOrEqual(4.5);
});

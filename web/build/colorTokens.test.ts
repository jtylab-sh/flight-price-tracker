import { Contrast, Hct, argbFromHex } from "@material/material-color-utilities";
import { describe, expect, it } from "vitest";
import { colorRoles } from "./colorTokens.ts";
import { SEED_COLOR } from "./config.ts";

const roles = colorRoles(SEED_COLOR);
const tone = (hex: string) => Hct.fromInt(argbFromHex(hex)).tone;

// Text roles and the backgrounds they sit on.
const PAIRS = [
  ["on-surface", "surface"],
  ["on-surface-variant", "surface"],
  ["on-surface-variant", "surface-container"],
  ["primary", "surface"],
  ["primary", "surface-container"],
  ["on-primary", "primary"],
  ["on-secondary-container", "secondary-container"],
  ["on-primary-container", "primary-container"],
] as const;

describe("colour roles", () => {
  it("use the mocks' seed as the light primary", () => {
    expect(roles.get("primary")?.[0]).toBe(SEED_COLOR);
  });

  it("include the shade behind dialogs, black in both modes", () => {
    expect(roles.get("scrim")).toEqual(["#000000", "#000000"]);
  });

  it.each(PAIRS)(
    "%s on %s reaches AA (4.5:1) in both modes",
    (text, background) => {
      const [textLight, textDark] = roles.get(text) ?? ["", ""];
      const [backLight, backDark] = roles.get(background) ?? ["", ""];
      expect(
        Contrast.ratioOfTones(tone(textLight), tone(backLight)),
      ).toBeGreaterThanOrEqual(4.5);
      expect(
        Contrast.ratioOfTones(tone(textDark), tone(backDark)),
      ).toBeGreaterThanOrEqual(4.5);
    },
  );
});

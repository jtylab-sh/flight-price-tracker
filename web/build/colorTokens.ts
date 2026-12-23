import {
  Hct,
  MaterialDynamicColors,
  SchemeTonalSpot,
  argbFromHex,
  hexFromArgb,
} from "@material/material-color-utilities";
import type { Plugin } from "vite";

const MODULE_ID = "virtual:color-tokens.css";
const RESOLVED_ID = `\0${MODULE_ID}`;

/** Light and dark hex value of every Material 3 colour role, by role name. */
export function colorRoles(seedHex: string): Map<string, [string, string]> {
  const seed = Hct.fromInt(argbFromHex(seedHex));
  const light = new SchemeTonalSpot(seed, false, 0);
  const dark = new SchemeTonalSpot(seed, true, 0);
  const roles = new Map<string, [string, string]>();
  const colors = new MaterialDynamicColors();
  // The library's list leaves out the scrim, the shade behind a dialog.
  for (const color of [...colors.allColors, colors.scrim()]) {
    roles.set(color.name.replaceAll("_", "-"), [
      hexFromArgb(color.getArgb(light)),
      hexFromArgb(color.getArgb(dark)),
    ]);
  }
  // Tonal spot mutes the seed, but the approved mocks use the seed itself as
  // the light primary. colorTokens.test.ts keeps its contrast at AA.
  const primary = roles.get("primary");
  if (primary) roles.set("primary", [seedHex.toLowerCase(), primary[1]]);
  return roles;
}

/** The colour roles as `light-dark()` custom properties. */
export function colorTokensCss(seedHex: string): string {
  const lines = [...colorRoles(seedHex)].map(
    ([name, [light, dark]]) =>
      `  --md-sys-color-${name}: light-dark(${light}, ${dark});`,
  );
  return `:root {\n${lines.join("\n")}\n}\n`;
}

/** Serves the generated colour tokens as `virtual:color-tokens.css`. */
export function colorTokens(seedHex: string): Plugin {
  return {
    name: "color-tokens",
    resolveId(id) {
      return id === MODULE_ID ? RESOLVED_ID : null;
    },
    load(id) {
      return id === RESOLVED_ID ? colorTokensCss(seedHex) : null;
    },
  };
}

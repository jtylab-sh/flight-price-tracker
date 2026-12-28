import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { expect, test } from "vitest";

// The server's policy names by hash what the page runs or styles inline, and
// the map's host. The walks see one that went wrong only when their browsers
// use it; Safari alone uses the style that stops the page from scrolling.
const read = (path: string) =>
  readFileSync(join(import.meta.dirname, path), "utf8");
const POLICY = read("../../server/src/http/content_security.rs");

/** The first group of `pattern` in `text`. */
function part(text: string, pattern: RegExp) {
  const found = pattern.exec(text)?.[1];
  if (found === undefined) throw new Error(`nothing matches ${pattern.source}`);
  return found;
}

const hashOf = (text: string) =>
  `'sha256-${createHash("sha256").update(text).digest("base64")}'`;

test("the policy lets the theme script of index.html run", () => {
  const script = part(read("../index.html"), /<script>(.*?)<\/script>/s);
  expect(POLICY).toContain(hashOf(script));
});

test.each(["interactions/usePress", "overlays/usePreventScroll"])(
  "the policy allows the style React Aria adds in %s",
  (name) => {
    const components = createRequire(import.meta.url).resolve(
      "react-aria-components",
    );
    const aria = createRequire(components).resolve("react-aria/package.json");
    const code = readFileSync(
      join(dirname(aria), `dist/private/${name}.mjs`),
      "utf8",
    );
    const style = part(code, /style\.textContent = `(.*?)`\.trim\(\)/s)
      .replace(/\$\{\S+PRESSABLE_ATTRIBUTE\}/, "data-react-aria-pressable")
      .trim();
    expect(POLICY).toContain(hashOf(style));
  },
);

test("the policy lets the browser reach the map's host", () => {
  const style = part(read("../src/ui/Globe/map.ts"), /light: "(.*?)"/);
  expect(POLICY).toContain(` ${new URL(style).origin};`);
});

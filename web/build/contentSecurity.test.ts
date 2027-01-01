import { createHash } from "node:crypto";
import { globSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { expect, test } from "vitest";

// The server's policy names by hash what the page runs or styles inline, and
// the map's host. The walks see one that went wrong only when their browsers
// use it; Safari alone uses the style that stops the page from scrolling.
// Line ends as a browser reads them, however the files were checked out.
const read = (path: string) =>
  readFileSync(path, "utf8").replaceAll("\r\n", "\n");
const here = (path: string) => read(join(import.meta.dirname, path));

/** The first group of `pattern` in `text`. */
function part(text: string, pattern: RegExp) {
  const found = pattern.exec(text)?.[1];
  if (found === undefined) throw new Error(`nothing matches ${pattern.source}`);
  return found;
}

/** The first group of every match of `pattern`, a global one, in `text`. */
const parts = (text: string, pattern: RegExp) =>
  [...text.matchAll(pattern)].flatMap(([, found]) => found ?? []);

/** What a directive of the app's policy allows besides the app itself. */
function allowed(directive: string) {
  const policy = here("../../server/src/http/content_security.rs");
  const lines = part(policy, /const APP: &str = concat!\((.*?)\n\);/s);
  const text = parts(lines, /^ *"(.*)",$/gm).join("");
  const sources = part(text, new RegExp(`(?:^|; )${directive} ([^;]*)`));
  return sources.split(" ").filter((source) => source && source !== "'self'");
}

const hashOf = (text: string) =>
  `'sha256-${createHash("sha256").update(text).digest("base64")}'`;

/** Every module of React Aria's packages, as installed. */
function reactAriaModules() {
  const components = createRequire(import.meta.url).resolve(
    "react-aria-components/package.json",
  );
  const { resolve } = createRequire(components);
  return [
    components,
    resolve("react-aria/package.json"),
    resolve("react-stately/package.json"),
  ].flatMap((found) => {
    const modules = globSync("dist/**/*.mjs", { cwd: dirname(found) });
    expect(modules.length).toBeGreaterThan(0);
    return modules.map((path) => read(join(dirname(found), path)));
  });
}

/** A `<style>` made by name, by JSX too, or any markup set as text. */
const ADDS_STYLE =
  /(?<!Attribute)\(\s*(["'`])style\1\s*[,)]|(?:inner|outer)HTML\s*[=:]|insertAdjacentHTML\(/g;

/** The styles a module sets as text, with its constants filled in. */
const stylesOf = (code: string) =>
  parts(code, /\.textContent = `(.*?)`\.trim\(\)/gs).map((style) =>
    style
      .replace(/\$\{([\w$]+)\}/g, (_, name: string) =>
        part(
          code,
          new RegExp(`const ${name.replaceAll("$", "\\$")} = '(.*?)';`),
        ),
      )
      .trim(),
  );

test("the only inline script is the one in index.html", () => {
  const scripts = parts(here("../index.html"), /<script>(.*?)<\/script>/gs);
  expect(scripts).toHaveLength(1);
  expect(allowed("script-src")).toEqual(scripts.map(hashOf));
});

test("the only inline styles are those React Aria adds", () => {
  const adding = reactAriaModules().filter(
    (code) => code.search(ADDS_STYLE) >= 0,
  );
  const styles = adding.flatMap(stylesOf);
  // One that this test cannot read is not one it may pass over.
  expect(styles).toHaveLength(
    adding.flatMap((code) => code.match(ADDS_STYLE)).length,
  );
  expect(allowed("style-src").sort()).toEqual(styles.map(hashOf).sort());
}, 60_000);

test("the only other host is that of the map's styles", () => {
  const map = here("../src/ui/Globe/map.ts");
  const styles = part(map, /const STYLES: .*? = \{(.*?)\};/s);
  const hosts = parts(styles, /^ *\w+: "(.*)",$/gm).map(
    (url) => new URL(url).origin,
  );
  // Every theme has an address, and this test has read each of them.
  expect(hosts).toHaveLength(styles.trim().split("\n").length);
  expect(allowed("connect-src")).toEqual([...new Set(hosts)]);
});

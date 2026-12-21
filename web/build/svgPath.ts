import { readFile } from "node:fs/promises";
import type { Plugin } from "vite";

const SUFFIX = ".svg?path";

/**
 * `import d from "x.svg?path"` gives the `d` attribute of the file's single
 * path. Material Symbols are one path each, so icons inline as a short string
 * and no icon font or SVG loader is needed.
 */
export function svgPath(): Plugin {
  return {
    name: "svg-path",
    enforce: "pre",
    async load(id) {
      if (!id.endsWith(SUFFIX)) return null;
      const file = id.slice(0, -"?path".length);
      const d = /\sd="([^"]+)"/.exec(await readFile(file, "utf8"))?.[1];
      if (!d) throw new Error(`no path data in ${file}`);
      return { code: `export default ${JSON.stringify(d)};`, moduleType: "js" };
    },
  };
}

import compile from "@eloqnt/icu-minify/compile";
import type { Plugin } from "vite";

interface Catalog {
  [key: string]: string | Catalog;
}

export function compileCatalog(catalog: Catalog): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(catalog).map(([key, value]) => [
      key,
      typeof value === "string" ? compile(value) : compileCatalog(value),
    ]),
  );
}

/**
 * Precompiles the ICU messages of every catalog, so the browser gets ready
 * to format data and never downloads a message parser.
 */
export function icuMessages(): Plugin {
  return {
    name: "icu-messages",
    enforce: "pre",
    transform: {
      filter: { id: /\/i18n\/messages\/[a-z]+\.json$/ },
      handler(code) {
        return JSON.stringify(compileCatalog(JSON.parse(code) as Catalog));
      },
    },
  };
}

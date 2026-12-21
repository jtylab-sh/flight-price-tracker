import { describe, expect, it } from "vitest";
import en from "./messages/en.json";
import it_ from "./messages/it.json";

interface Catalog {
  [key: string]: string | Catalog;
}

function entries(catalog: Catalog, prefix = ""): [string, string][] {
  return Object.entries(catalog).flatMap(([key, value]) =>
    typeof value === "string"
      ? [[prefix + key, value]]
      : entries(value, `${prefix}${key}.`),
  );
}

describe("message catalogs", () => {
  it("have the same keys in every language", () => {
    const keys = (catalog: Catalog) =>
      entries(catalog)
        .map(([key]) => key)
        .sort();
    expect(keys(it_)).toEqual(keys(en));
  });

  it("contain no em or en dashes", () => {
    const text = [...entries(en), ...entries(it_)]
      .map(([, value]) => value)
      .join("\n");
    expect(text).not.toMatch(/[\u2013\u2014]/u);
  });
});

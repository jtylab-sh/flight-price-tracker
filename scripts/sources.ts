// Helpers shared by the data scripts.

export async function download(url: string): Promise<string> {
  const response = await fetch(url, {
    headers: { "User-Agent": "flight-price-tracker-data-script" },
  });
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  return response.text();
}

/**
 * Rows of cells, the first one the header, as objects keyed by the header.
 * `Key` names the columns the caller reads; a missing cell is "".
 */
export function toRecords<Key extends string>([
  header = [],
  ...body
]: string[][]): Record<Key, string>[] {
  return body.map(
    (cells) =>
      Object.fromEntries(
        header.map((key, i) => [key, cells[i] ?? ""]),
      ) as Record<Key, string>,
  );
}

/** An OpenTravelData file: `^` separated, with a header line. */
export const optdRecords = <Key extends string>(text: string) =>
  toRecords<Key>(
    text
      .split("\n")
      .filter(Boolean)
      .map((line) => line.split("^")),
  );

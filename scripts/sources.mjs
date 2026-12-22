// Helpers shared by the data scripts.

export async function download(url) {
  const response = await fetch(url, {
    headers: { "User-Agent": "flight-price-tracker-data-script" },
  });
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  return response.text();
}

/** Rows of cells, the first one the header, as objects keyed by the header. */
export function toRecords([header, ...body]) {
  return body.map((cells) =>
    Object.fromEntries(header.map((key, i) => [key, cells[i] ?? ""])),
  );
}

/** An OpenTravelData file: `^` separated, with a header line. */
export const optdRecords = (text) =>
  toRecords(
    text
      .split("\n")
      .filter(Boolean)
      .map((line) => line.split("^")),
  );

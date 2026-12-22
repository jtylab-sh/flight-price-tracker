// Budgets from the project plan, measured on the built files of
// `vite build --mode measure`, whose manifest gives the chunk graph.
// "First load" is everything the first paint waits for: the entry and its
// imports, the landing route (/ redirects to /trips) and the active catalog
// (the larger one is counted). Every other lazy module is measured on its own,
// as what it adds on top of the first load.
import { readdirSync, readFileSync, statSync } from "node:fs";

const manifest = JSON.parse(readFileSync("dist/.vite/manifest.json", "utf8"));
const keys = Object.keys(manifest);

function withImports(key, seen = new Set()) {
  if (seen.has(key)) return seen;
  seen.add(key);
  for (const imported of manifest[key].imports ?? [])
    withImports(imported, seen);
  return seen;
}

const toFiles = (set) => [...set].map((key) => `dist/${manifest[key].file}`);
const bytes = (key) => statSync(`dist/${manifest[key].file}`).size;
const catalogs = keys.filter((key) => key.startsWith("src/app/i18n/messages/"));
const largestCatalog = catalogs.reduce((a, b) =>
  bytes(a) >= bytes(b) ? a : b,
);
const landing = "src/features/trips/routes/TripsPage/index.tsx";
// The airport list is a lazy chunk of its own (a dynamic import of the repo's
// data file), with its own budget. Until a route imports the picker the chunk
// is not built, so the file itself is measured.
const airports = "../data/airports.json";
const entry = keys.find((key) => manifest[key].isEntry);
// The trip form carries React Aria's date range picker, combo box and
// number fields; the calendar of the date range is a chunk of its own,
// loaded when its popover opens. Since Explore shares the picker, the stay
// fields and the fare row, those come as chunks of their own, and gzip
// over several files costs the form about 3 KB more than one file did
// (104 KB). The trip type choice is React Aria's radio group, 1.8 KB on its
// own (110.4 KB with it, 108.6 KB with native radio buttons in December
// 2026). Every other lazy module gets 60 KB.
const formRoutes = [
  "src/features/trips/routes/NewTripPage/index.tsx",
  "src/features/trips/routes/EditTripPage/index.tsx",
];
// Explore carries the airport picker's combo box, number fields and a
// select, but no date picker (73 KB in December 2026).
const explore = "src/features/explore/routes/ExplorePage/index.tsx";

// The globe's map code (MapLibre and its CSS) loads after the first paint,
// and its worker is a file of its own, copied by the build as it is.
const globe = "src/ui/Globe/map.ts";
const mapCss = manifest[globe]
  ? [...withImports(globe)].flatMap((key) =>
      (manifest[key].css ?? []).map((file) => `dist/${file}`),
    )
  : [];
const otherCss = readdirSync("dist/assets")
  .filter((file) => file.endsWith(".css"))
  .map((file) => `dist/assets/${file}`)
  .filter((file) => !mapCss.includes(file));

const firstLoad = new Set();
for (const key of [entry, landing, largestCatalog]) withImports(key, firstLoad);

export default [
  {
    name: "First load JS",
    path: toFiles(firstLoad),
    limit: "170 KB",
    gzip: true,
  },
  { name: "CSS but the map's", path: otherCss, limit: "25 KB", gzip: true },
  ...keys
    .filter(
      (key) =>
        manifest[key].isDynamicEntry && !firstLoad.has(key) && key !== airports,
    )
    .map((key) => ({
      name: `Lazy: ${key}`,
      path: [
        ...toFiles([...withImports(key)].filter((dep) => !firstLoad.has(dep))),
        ...(key === globe ? mapCss : []),
      ],
      limit:
        key === globe
          ? "280 KB"
          : formRoutes.includes(key)
            ? "111 KB"
            : key === explore
              ? "76 KB"
              : "60 KB",
      gzip: true,
    })),
  {
    name: "Lazy: map worker",
    path: "dist/assets/maplibre-gl-worker-*.mjs",
    limit: "150 KB",
    gzip: true,
  },
  {
    name: "Lazy: airport data",
    path: manifest[airports] ? toFiles([airports]) : airports,
    limit: "130 KB",
    gzip: true,
  },
];

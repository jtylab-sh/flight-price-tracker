// Budgets from the project plan, measured on the built files of
// `vite build --mode measure`, whose manifest gives the chunk graph.
// "First load" is everything the first paint waits for: the entry and its
// imports, the landing route (/ redirects to /trips) and the active catalog
// (the larger one is counted). Every other lazy module is measured on its own,
// as what it adds on top of the first load.
import { readFileSync, statSync } from "node:fs";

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
// The trip form carries React Aria's date range picker and its calendar
// (one module: the picker imports the calendar's, so it cannot load later),
// about 103 KB; its budget is that plus a small margin. Every other lazy
// route gets 60 KB.
const formRoutes = [
  "src/features/trips/routes/NewTripPage/index.tsx",
  "src/features/trips/routes/EditTripPage/index.tsx",
];

const firstLoad = new Set();
for (const key of [entry, landing, largestCatalog]) withImports(key, firstLoad);

export default [
  {
    name: "First load JS",
    path: toFiles(firstLoad),
    limit: "170 KB",
    gzip: true,
  },
  { name: "All CSS", path: "dist/assets/*.css", limit: "25 KB", gzip: true },
  ...keys
    .filter(
      (key) =>
        manifest[key].isDynamicEntry && !firstLoad.has(key) && key !== airports,
    )
    .map((key) => ({
      name: `Lazy: ${key}`,
      path: toFiles([...withImports(key)].filter((dep) => !firstLoad.has(dep))),
      limit: formRoutes.includes(key) ? "106 KB" : "60 KB",
      gzip: true,
    })),
  {
    name: "Lazy: airport data",
    path: manifest[airports] ? toFiles([airports]) : airports,
    limit: "130 KB",
    gzip: true,
  },
];

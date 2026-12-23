// Fails when a small release would make people download the libraries or the
// map again. It builds the app as it is and with one line added to a module
// that nearly every other one uses, and compares the file names, which carry a
// hash of the content.
import { build, type Rolldown } from "vite";

const CHANGED = "/src/lib/logger/index.ts";
const LIBRARIES =
  /^assets\/(vendor|maplibre|maplibre-gl-worker)-[\w-]{8}\.\w+$/;

async function filesOf(line: string): Promise<string[]> {
  const result = (await build({
    logLevel: "error",
    build: { write: false },
    plugins: [
      {
        name: "one-line-change",
        transform: (code, id) =>
          id.endsWith(CHANGED) ? { code: `${code}\n${line}`, map: null } : null,
      },
    ],
  })) as Rolldown.RolldownOutput;
  return result.output.map(({ fileName }) => fileName).sort();
}

const before = await filesOf("");
const after = await filesOf("globalThis.changed = 1;");
const renamed = before.filter((file) => !after.includes(file));
const kept = before.filter((file) => LIBRARIES.test(file));
process.stdout.write(`renamed by one line: ${renamed.join(", ")}\n`);

if (renamed.length === 0) throw new Error(`${CHANGED} is not in the build`);
// Two scripts, their styles and the map's worker.
if (kept.length !== 5)
  throw new Error(`expected 5 library files, found: ${kept.join(", ")}`);
const lost = kept.filter((file) => renamed.includes(file));
if (lost.length > 0)
  throw new Error(
    `a one-line change renames ${lost.join(", ")}: see "Caching" in docs/architecture.md`,
  );

import type { Plugin, Rolldown } from "vite";
import { FIRST_PAGES } from "../src/app/firstPages.ts";
import { LANGUAGES } from "../src/app/i18n/language.ts";

/** The scripts and styles that `module` needs to run, by their addresses. */
function filesOf(bundle: Rolldown.OutputBundle, module: string): string[] {
  const files = new Set<string>();
  const add = (file: Rolldown.OutputBundle[string] | undefined) => {
    if (file?.type !== "chunk" || files.has(`/${file.fileName}`)) return;
    files.add(`/${file.fileName}`);
    for (const style of file.viteMetadata?.importedCss ?? [])
      files.add(`/${style}`);
    for (const name of file.imports) add(bundle[name]);
  };
  add(
    Object.values(bundle).find(
      (file) =>
        file.type === "chunk" && file.facadeModuleId?.endsWith(`/${module}`),
    ),
  );
  if (files.size === 0) throw new Error(`no file for ${module}`);
  return [...files];
}

/**
 * Writes the pages of `src/app/firstPages.ts` into `index.html` with the names
 * of their files, for its inline script. As data: that script stays the same
 * in every build, as the hash in the server's content security policy needs.
 * The development server has no such files, so there only the reads go in.
 */
export function firstPages(): Plugin {
  return {
    name: "first-pages",
    transformIndexHtml: {
      order: "post",
      handler: (html, { bundle }) => {
        // The HTML names the files of the entry already.
        const entry = bundle ? filesOf(bundle, "index.html") : [];
        const added = (module: string) =>
          bundle
            ? filesOf(bundle, module).filter((file) => !entry.includes(file))
            : [];
        const data = {
          pages: FIRST_PAGES.map(({ address, module, reads }) => ({
            address,
            reads,
            files: added(module),
          })),
          texts: Object.fromEntries(
            LANGUAGES.map((language) => [
              language,
              added(`src/app/i18n/messages/${language}.json`),
            ]),
          ),
        };
        const place = 'id="first-pages">';
        if (!html.includes(place)) throw new Error("no place for first pages");
        return html.replace(place, () => place + JSON.stringify(data));
      },
    },
  };
}

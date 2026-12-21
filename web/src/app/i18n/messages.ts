import type en from "./messages/en.json";
import type { Language } from "./language";

export type Messages = typeof en;

// One chunk per language, so only the active one downloads. The build turns
// each catalog's ICU strings into precompiled messages (build/icuMessages.ts).
const catalogs = import.meta.glob<Messages>("./messages/*.json", {
  import: "default",
});

export async function loadMessages(language: Language): Promise<Messages> {
  const load = catalogs[`./messages/${language}.json`];
  if (!load) throw new Error(`no catalog for ${language}`);
  return load();
}

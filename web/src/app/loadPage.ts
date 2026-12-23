import type { ComponentType } from "react";
import { FullLoad } from "./shell/FullLoad";

let opened = false;

/**
 * A page's code. A tab left open across a release asks for files the server
 * no longer has: the wanted page is then loaded in full, with the new release.
 * Only in a tab that has opened a page, so a file that stays missing cannot
 * reload forever, and only while the server answers, so being offline keeps
 * the tab.
 */
export async function loadPage(
  load: () => Promise<ComponentType>,
): Promise<ComponentType> {
  try {
    const page = await load();
    opened = true;
    return page;
  } catch (error) {
    const answers = opened && (await fetch("/").catch(() => null))?.ok;
    if (answers) return FullLoad;
    throw error;
  }
}

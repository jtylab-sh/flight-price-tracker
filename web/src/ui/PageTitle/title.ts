/** A name, the same in every language, as in index.html. */
export const APP = "Flight Price Tracker";

// The tab's title. It can name a trip, so it is set here only: a page that is
// covered goes on drawing, and must not name one meanwhile.
let title = APP;
let isCovered = false;

export function setTitle(name: string): void {
  title = `${name} · ${APP}`;
  if (!isCovered) document.title = title;
}

/** Until `showTitle` the tab has the app's name. */
export function coverTitle(): void {
  isCovered = true;
  document.title = APP;
}

/** Gives the page its title back, or `name`. */
export function showTitle(name = title): void {
  isCovered = false;
  document.title = name;
}

/**
 * Whether the focus is in an open list, calendar or dialog, which are drawn
 * outside the app's root. What appears in the page with a late answer must
 * not take it from there: the list would close under the person's hands. The
 * browser refuses a focus behind them only once React Aria has hidden what is
 * new, which can be too late.
 */
export function isOverlayFocused(): boolean {
  const at = document.activeElement;
  return at !== null && at !== document.body && !at.closest("#root");
}

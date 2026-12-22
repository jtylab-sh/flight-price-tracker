/** What a trip sends, and what a new trip starts with (Settings). */
export const NOTIFY_KINDS = ["newLowAlerts", "weeklyDigest"] as const;
export type NotifyKind = (typeof NOTIFY_KINDS)[number];
export type NotifyChoices = Record<NotifyKind, boolean>;

/** The switches that are on, as `Checkboxes` holds them. */
export const notifyList = (choices: NotifyChoices): NotifyKind[] =>
  NOTIFY_KINDS.filter((kind) => choices[kind]);

/** Each switch, from the ones that are on. */
export const notifyChoices = (on: readonly NotifyKind[]): NotifyChoices => ({
  newLowAlerts: on.includes("newLowAlerts"),
  weeklyDigest: on.includes("weeklyDigest"),
});

/**
 * What the trip page says the trip does not send; null when it sends both.
 * Only `false` is off, so an answer without the fields reads as on.
 */
export function notifyOff(
  trip: Partial<NotifyChoices>,
): "newLow" | "digest" | "both" | null {
  const newLow = trip.newLowAlerts !== false;
  const digest = trip.weeklyDigest !== false;
  if (!newLow) return digest ? "newLow" : "both";
  return digest ? null : "digest";
}

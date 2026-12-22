import type { Schemas } from "../../api";

export type Source = Schemas["Source"];
export type SourceInfo = Schemas["SourceInfo"];
export type SourceCheck = Schemas["SourceCheck"];

// Every value this build knows. A newer server may send more: those get a
// neutral text, so an older web build never breaks on a newer server.
const SOURCES: Record<Source, true> = {
  serpapi: true,
  ryanair: true,
  travelpayouts: true,
};
const SKIPS: Record<Schemas["SkipReason"], true> = {
  monthly_cap: true,
  daily_share: true,
  trip_interval: true,
  currency: true,
  no_dates: true,
};
const FAILURES: Record<Schemas["CheckFailure"], true> = {
  unreachable: true,
  rate_limited: true,
  source_error: true,
  token_refused: true,
  bad_answer: true,
  internal: true,
};

const known = <T extends string>(values: Record<T, true>, value: string) =>
  Object.hasOwn(values, value) ? (value as T) : null;

/** The source's message key; "other" for one this build does not know. */
export const sourceKey = (source: string): Source | "other" =>
  known(SOURCES, source) ?? "other";

/** The failure's message key; "other" for one this build does not know. */
export const failureKey = (
  failure: string,
): Schemas["CheckFailure"] | "other" => known(FAILURES, failure) ?? "other";

/** What a source did in the trip's last check, as the trip page words it. */
export type CheckState =
  | { key: "answered"; prices: number; leftOut: number }
  | {
      key: "monthly_cap" | "daily_share" | "currency" | "no_dates" | "skipped";
    }
  | { key: "trip_interval"; hours: number }
  | { key: "failed"; failure: Schemas["CheckFailure"] | "other" }
  | { key: "held"; until: string }
  | { key: "wasHeld" | "notSetUp" | "unknown" };

/** Whether a hold has not ended yet. */
const holding = (until: string, now: number) => Date.parse(until) > now;

/**
 * What one source did. A held source was not called: it says so, held
 * while the hold lasts. A skip for the trip interval needs the source's
 * interval from the server (`info`), else it is a plain skip.
 */
export function checkState(
  check: SourceCheck,
  info: SourceInfo | undefined,
  now: number,
): CheckState {
  if (check.hold)
    return holding(check.hold.until, now)
      ? { key: "held", until: check.hold.until }
      : { key: "wasHeld" };
  switch (check.outcome as string) {
    case "answered":
      return {
        key: "answered",
        prices: check.prices,
        leftOut: check.leftOut,
      };
    case "skipped":
      return skipState(check.skipped, info);
    case "failed":
      return { key: "failed", failure: failureKey(check.failure ?? "") };
    default:
      return { key: "unknown" };
  }
}

function skipState(
  reason: string | null,
  info: SourceInfo | undefined,
): CheckState {
  const skip = known(SKIPS, reason ?? "");
  if (skip !== "trip_interval") return { key: skip ?? "skipped" };
  const hours = info?.tripIntervalHours;
  return hours == null ? { key: "skipped" } : { key: skip, hours };
}

export interface ReportRow {
  source: Source;
  state: CheckState;
}

/**
 * The trip's sources and what each did in its last check, in the order
 * asked, then the ones it chose that this server does not have (they are
 * passed over, so the check does not report them). `infos` is undefined
 * until the server's answer arrives; `now` is from `useNow`.
 */
export function reportRows(
  report: readonly SourceCheck[],
  chosen: readonly Source[] | null | undefined,
  infos: readonly SourceInfo[] | undefined,
  now: number,
): ReportRow[] {
  const infoOf = (source: Source) =>
    infos?.find((info) => info.source === source);
  const rows: ReportRow[] = report.map((check) => ({
    source: check.source,
    state: checkState(check, infoOf(check.source), now),
  }));
  for (const source of chosen ?? []) {
    const reported = report.some((check) => check.source === source);
    if (infos && !reported && !infoOf(source)?.configured)
      rows.push({ source, state: { key: "notSetUp" } });
  }
  return rows;
}

/** Sources this server asks. */
export const configuredSources = (infos: readonly SourceInfo[]) =>
  infos.filter((info) => info.configured);

/**
 * Whether the trip page shows the sources block: not on a server with one
 * source, where it would only repeat the source named on each option.
 */
export const showReport = (
  rows: readonly ReportRow[],
  infos: readonly SourceInfo[] | undefined,
) =>
  rows.length > 1 ||
  (rows.length === 1 && configuredSources(infos ?? []).length > 1);

/** A source as Settings words it: on, held, or off and why. */
export type SourceStatus =
  | { key: "on" | "off" | "noKey" | "notEnabled" }
  | { key: "held"; until: string };

export function sourceStatus(info: SourceInfo, now: number): SourceStatus {
  if (info.hold && holding(info.hold.until, now))
    return { key: "held", until: info.hold.until };
  if (info.configured) return { key: "on" };
  switch (info.off as string | null) {
    case "no_key":
      return { key: "noKey" };
    case "not_enabled":
      return { key: "notEnabled" };
    default:
      return { key: "off" };
  }
}

/** The caps of a configured source with a quota; null otherwise. */
export function capsOf(info: SourceInfo) {
  const { configured, monthlyCap: monthly, tripIntervalHours: hours } = info;
  return configured && monthly !== null && hours !== null
    ? { monthly, hours }
    : null;
}

/** What a configured source with a quota spent, shown to the admin only; null otherwise. */
export function usageOf(info: SourceInfo) {
  const { monthlyCap: cap, dailyShare: share } = info;
  const { callsThisMonth: month, callsToday: today } = info;
  if (!info.configured || cap === null || share === null) return null;
  return month === null || today === null
    ? null
    : { month, cap, today, share, resetsAt: info.resetsAt };
}

/** A Ryanair round trip: two one-way fares this server paired. */
export const isPair = (option: { source: string }) =>
  option.source === "ryanair";

/** The sources whose kind the trip page explains: the ones it asks, known to this build. */
export const explainedSources = (rows: readonly ReportRow[]): Source[] =>
  rows.flatMap(({ source, state }) => {
    const key = sourceKey(source);
    return key === "other" || state.key === "notSetUp" ? [] : [key];
  });

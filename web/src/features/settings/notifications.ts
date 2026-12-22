import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api";
import type { NotifyChoices } from "../trips/notify";

export type NotificationSettings = Schemas["NotificationSettings"];
export type TestResult = Schemas["TestResult"];

export const notificationsQuery = queryOptions({
  queryKey: ["notifications"],
  queryFn: () => unwrap(api.GET("/api/me/notifications")),
  // Long enough that the route loader's read is not repeated on mount.
  staleTime: 30_000,
});

type Changes = Schemas["NotificationChanges"];

/**
 * Changes the notification settings; what is left out stays. Saves run one
 * after another, so quick changes end in the last one.
 */
function useSaveSettings<T>(changes: (value: T) => Changes) {
  const queryClient = useQueryClient();
  return useMutation({
    scope: { id: "notification-settings" },
    mutationFn: (value: T) =>
      unwrap(api.PUT("/api/me/notifications", { body: changes(value) })),
    onSuccess: (settings) => {
      queryClient.setQueryData(notificationsQuery.queryKey, settings);
    },
  });
}

/** Replaces the account's notification URLs; an empty list removes them. */
export const useSaveUrls = () =>
  useSaveSettings((urls: string[]) => ({ urls }));

/** Changes what new trips start with; existing trips keep their own. */
export const useSaveTripDefaults = () =>
  useSaveSettings((defaults: NotifyChoices) => defaults);

/** Sends a test message to the saved URLs. */
export function useSendTest() {
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/me/notifications/test")),
  });
}

/** Sends this account's weekly digest now; it does not count as the week's. */
export function useSendDigest() {
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/me/notifications/digest")),
  });
}

/** The URLs typed in the field: one per line, blank lines skipped. */
export function parseUrls(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

/** Every message key the section can show for a failure or a test result. */
export type Outcome =
  | "tooManyUrls"
  | "notAnAppriseUrl"
  | "schemeNotAllowed"
  | "alertsOff"
  | "noUrls"
  | "testSentRecently"
  | "noActiveTrips"
  | "testDelivered"
  | "digestDelivered"
  | "unreachable"
  | "refused"
  | "failed"
  | "generic";

const BY_CODE: Record<string, Outcome> = {
  too_many_urls: "tooManyUrls",
  not_an_apprise_url: "notAnAppriseUrl",
  scheme_not_allowed: "schemeNotAllowed",
  alerts_off: "alertsOff",
  no_notification_urls: "noUrls",
  test_sent_recently: "testSentRecently",
  no_active_trips: "noActiveTrips",
};

/** What a failed save or test means for the user. */
export function failureOutcome(error: unknown): Outcome {
  if (!(error instanceof ApiError)) return "generic";
  const code = error.problem?.code ?? error.problem?.errors?.[0]?.code;
  return (code && BY_CODE[code]) ?? "generic";
}

/** What a message sent now that reached Apprise means for the user. */
export function testOutcome(
  result: TestResult,
  delivered: Outcome = "testDelivered",
): Outcome {
  if (result.delivered) return delivered;
  return result.error ?? "failed";
}

/** What the last test (or digest sent now) said, if one was sent. */
export function lastTest(
  error: unknown,
  result: TestResult | undefined,
  delivered: Outcome = "testDelivered",
): Outcome | null {
  if (error) return failureOutcome(error);
  return result ? testOutcome(result, delivered) : null;
}

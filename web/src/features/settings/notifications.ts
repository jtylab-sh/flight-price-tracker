import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api";

export type NotificationSettings = Schemas["NotificationSettings"];
export type TestResult = Schemas["TestResult"];

export const notificationsQuery = queryOptions({
  queryKey: ["notifications"],
  queryFn: () => unwrap(api.GET("/api/me/notifications")),
  // Long enough that the route loader's read is not repeated on mount.
  staleTime: 30_000,
});

/** Replaces the account's notification URLs; an empty list removes them. */
export function useSaveUrls() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (urls: string[]) =>
      unwrap(api.PUT("/api/me/notifications", { body: { urls } })),
    onSuccess: (settings) => {
      queryClient.setQueryData(notificationsQuery.queryKey, settings);
    },
  });
}

/** Sends a test message to the saved URLs. */
export function useSendTest() {
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/me/notifications/test")),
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
  | "testDelivered"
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
};

/** What a failed save or test means for the user. */
export function failureOutcome(error: unknown): Outcome {
  if (!(error instanceof ApiError)) return "generic";
  const code = error.problem?.code ?? error.problem?.errors?.[0]?.code;
  return (code && BY_CODE[code]) ?? "generic";
}

/** What a test that reached Apprise means for the user. */
export function testOutcome(result: TestResult): Outcome {
  if (result.delivered) return "testDelivered";
  return result.error ?? "failed";
}

/** What the last test said, if one was sent. */
export function lastTest(
  error: unknown,
  result: TestResult | undefined,
): Outcome | null {
  if (error) return failureOutcome(error);
  return result ? testOutcome(result) : null;
}

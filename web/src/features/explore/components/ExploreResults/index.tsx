import type { UseQueryResult } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslations } from "use-intl";
import { ApiError, type Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { focusMain } from "../../../../app/shell/Shell";
import { useNow } from "../../../../lib/now";
import { Button } from "../../../../ui/Button";
import { ExternalLink } from "../../../../ui/ExternalLink";
import {
  cloudOff,
  error,
  flightTakeoff,
  travelExplore,
} from "../../../../ui/icons";
import { LoadError } from "../../../../ui/LoadError";
import { Skeleton } from "../../../../ui/Skeleton";
import { isUnavailable } from "../../queries";
import type { ExploreSearch } from "../../search";
import { ExploreMessage } from "../ExploreMessage";
import styles from "./index.module.css";

const DOCS =
  "https://github.com/jtylab-sh/flight-price-tracker/blob/main/docs/configuration.md#price-sources";

interface Props {
  server: Schemas["ServerInfo"];
  search: ExploreSearch;
  results: UseQueryResult<Schemas["PriceOption"][]>;
  /** The ranking, when there is one. */
  children: ReactNode;
}

/**
 * The destinations, or why there are none: no Travelpayouts on this
 * server, no airports chosen, the first answer on its way, a failure, or
 * nothing that matches.
 */
export function ExploreResults({ server, search, results, children }: Props) {
  const t = useTranslations("explore");
  const travelpayouts = server.sources.find(
    ({ source }) => source === "travelpayouts",
  );
  if (!travelpayouts?.configured)
    return (
      <ExploreMessage icon={cloudOff} title={t("noSourceTitle")}>
        <p>
          {t("noSourceBody", {
            setting: travelpayouts?.setting ?? "TRAVELPAYOUTS_TOKEN",
          })}
        </p>
        <ExternalLink href={DOCS}>{t("noSourceDocs")}</ExternalLink>
      </ExploreMessage>
    );
  if (search.origins.length === 0)
    return (
      <ExploreMessage icon={flightTakeoff} title={t("noOriginsTitle")}>
        <p>{t("noOriginsBody")}</p>
      </ExploreMessage>
    );
  const failure = results.isError && <Failure results={results} />;
  if (results.isPending)
    return (
      <div className={styles.skeleton}>
        {[0, 1, 2, 3, 4].map((key) => (
          <Skeleton key={key} className={styles.row} />
        ))}
      </div>
    );
  return (
    <>
      {failure}
      {results.data?.length === 0 ? (
        <ExploreMessage icon={travelExplore} title={t("nothingTitle")}>
          <p>{t("nothingBody")}</p>
        </ExploreMessage>
      ) : (
        children
      )}
    </>
  );
}

function Failure({ results }: { results: Props["results"] }) {
  const t = useTranslations("explore");
  const tForm = useTranslations("tripForm");
  // The fields of the search, as the form names them.
  const labels: Partial<Record<string, string>> = {
    origins: t("from"),
    month: t("month"),
    maxPrice: t("maxPrice"),
    minStayDays: tForm("minDays"),
    maxStayDays: tForm("maxDays"),
  };
  const format = useFormat();
  const now = useNow();
  const retry = () => {
    focusMain();
    void results.refetch();
  };
  const { error: failure } = results;
  if (isUnavailable(failure)) {
    // The server's wait counts from its answer; asking sooner is refused.
    const retryAt =
      failure.retryAfter === null
        ? null
        : results.errorUpdatedAt + failure.retryAfter * 1000;
    const waiting = retryAt !== null && now < retryAt;
    const used = failure.status === 429;
    return (
      <ExploreMessage
        icon={cloudOff}
        title={t(used ? "limitTitle" : "unavailableTitle")}
      >
        <p>
          {t(used ? "limitBody" : "unavailableBody")}{" "}
          {waiting &&
            t("retryAt", { time: format.relativeTime(new Date(retryAt), now) })}
        </p>
        <Button variant="tonal" onPress={retry} isDisabled={waiting}>
          {t("retry")}
        </Button>
      </ExploreMessage>
    );
  }
  if (failure instanceof ApiError && failure.status < 500) {
    const errors = failure.problem?.errors ?? [];
    const names = errors.flatMap(({ field }) => {
      const name = labels[field];
      return name === undefined ? [] : [t("fieldName", { field: name })];
    });
    // Named only when the screen knows every one of them.
    const known = names.length > 0 && names.length === errors.length;
    return (
      <ExploreMessage icon={error} title={t("refusedTitle")}>
        <p>
          {known
            ? t("refusedFields", {
                fields: format.list(names),
              })
            : t("refusedBody")}
        </p>
      </ExploreMessage>
    );
  }
  return (
    <LoadError
      message={t("loadFailed")}
      retryLabel={t("retry")}
      onRetry={retry}
      stale={results.data !== undefined}
    />
  );
}

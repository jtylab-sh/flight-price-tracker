import { useQuery } from "@tanstack/react-query";
import { useLocation } from "react-router";
import { useTranslations } from "use-intl";
import { PageSkeleton } from "../../../../app/shell/PageSkeleton";
import { LoadError } from "../../../../ui/LoadError";
import { PageTitle } from "../../../../ui/PageTitle";
import { TripForm } from "../../components/TripForm";
import { notificationsQuery } from "../../../settings/queries";
import { newTripForm, tripStart } from "../../form";
import { serverInfoQuery } from "../../queries";
import { toNewTrip } from "../../trips";
import { useCreateTrip } from "../../useCreateTrip";
import { useSubmitProblems } from "../../useSubmitProblems";
import styles from "./index.module.css";

export function NewTripPage() {
  const t = useTranslations("tripForm");
  const server = useQuery(serverInfoQuery);
  const defaults = useQuery(notificationsQuery);
  const create = useCreateTrip();
  const problems = useSubmitProblems(create.error, server.data);
  // Opened from Explore: filled in, and Cancel steps back there.
  const start = tripStart(useLocation().state);
  return (
    <section className={styles.page} aria-labelledby="new-trip-title">
      <PageTitle id="new-trip-title">{t("addTitle")}</PageTitle>
      {/* The form starts from the defaults, or without them when they fail.
          `isFetched` never turns false again, which would wipe what was typed. */}
      {server.data && defaults.isFetched ? (
        <TripForm
          initial={{ ...newTripForm(defaults.data), ...start?.trip }}
          alertsAvailable={defaults.data?.alertsAvailable ?? false}
          server={server.data}
          serverErrors={problems.fieldErrors}
          formError={problems.formError}
          isPending={create.isPending}
          submitLabel={t("save")}
          cancelTo={start?.cancelTo ?? "/trips"}
          cancelBack={start !== null}
          onSubmit={(values) => {
            create.mutate(toNewTrip(values));
          }}
        />
      ) : server.isError ? (
        <LoadError
          message={t("loadFailed")}
          retryLabel={t("retry")}
          onRetry={() => void server.refetch()}
        />
      ) : (
        <PageSkeleton />
      )}
    </section>
  );
}

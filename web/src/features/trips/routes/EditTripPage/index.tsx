import { useQuery } from "@tanstack/react-query";
import { useParams } from "react-router";
import { useTranslations } from "use-intl";
import { isNotFound } from "../../../../api";
import { PageSkeleton } from "../../../../app/shell/PageSkeleton";
import { useGoOn } from "../../../../app/shell/Shell";
import { LoadError } from "../../../../ui/LoadError";
import { PageTitle } from "../../../../ui/PageTitle";
import { TripForm } from "../../components/TripForm";
import { TripNotFound } from "../../components/TripNotFound";
import { notificationsQuery } from "../../../settings/queries";
import { tripId } from "../../loaders";
import { useUpdateTrip } from "../../mutations";
import { serverInfoQuery, useTrip } from "../../queries";
import { tripChanges } from "../../tripChanges";
import { toFormValues } from "../../trips";
import { useSubmitProblems } from "../../useSubmitProblems";
import styles from "./index.module.css";

export function EditTripPage() {
  const id = tripId(useParams().id);
  return id === null ? <TripNotFound /> : <EditTrip key={id} id={id} />;
}

function EditTrip({ id }: { id: number }) {
  const t = useTranslations("tripForm");
  const trip = useTrip(id);
  const server = useQuery(serverInfoQuery);
  const notifications = useQuery(notificationsQuery);
  const update = useUpdateTrip(id);
  useGoOn(update.isSuccess && `/trips/${String(id)}`);
  const problems = useSubmitProblems(update.error, server.data);
  if (isNotFound(trip.error)) return <TripNotFound />;
  const failed = trip.isError || server.isError;
  return (
    <section className={styles.page} aria-labelledby="edit-trip-title">
      <PageTitle id="edit-trip-title">{t("editTitle")}</PageTitle>
      {/* Not from the list's copy: the form keeps what it starts with. */}
      {trip.data && !trip.isPlaceholderData && server.data ? (
        <TripForm
          initial={toFormValues(trip.data.trip)}
          alertsAvailable={notifications.data?.alertsAvailable ?? false}
          server={server.data}
          serverErrors={problems.fieldErrors}
          formError={problems.formError}
          isPending={update.isPending || update.isSuccess}
          submitLabel={t("save")}
          cancelTo={`/trips/${String(id)}`}
          isEdit
          onSubmit={(values, start) => {
            update.mutate(tripChanges(start, values));
          }}
        />
      ) : failed ? (
        <LoadError
          message={t("loadFailed")}
          retryLabel={t("retry")}
          onRetry={() => {
            void trip.refetch();
            void server.refetch();
          }}
        />
      ) : (
        <PageSkeleton />
      )}
    </section>
  );
}

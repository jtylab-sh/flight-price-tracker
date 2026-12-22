import { useQuery } from "@tanstack/react-query";
import { useTranslations } from "use-intl";
import { PageSkeleton } from "../../../../app/shell/PageSkeleton";
import { LoadError } from "../../components/LoadError";
import { TripForm } from "../../components/TripForm";
import { emptyTripForm } from "../../form";
import { useCreateTrip } from "../../mutations";
import { serverInfoQuery } from "../../queries";
import { toNewTrip } from "../../trips";
import { useSubmitProblems } from "../../useSubmitProblems";
import styles from "./index.module.css";

export function NewTripPage() {
  const t = useTranslations("tripForm");
  const server = useQuery(serverInfoQuery);
  const create = useCreateTrip();
  const problems = useSubmitProblems(create.error, server.data);
  return (
    <section className={styles.page} aria-labelledby="new-trip-title">
      <h1 id="new-trip-title">{t("addTitle")}</h1>
      {server.data ? (
        <TripForm
          initial={emptyTripForm}
          server={server.data}
          serverErrors={problems.fieldErrors}
          formError={problems.formError}
          isPending={create.isPending}
          submitLabel={t("save")}
          cancelTo="/trips"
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

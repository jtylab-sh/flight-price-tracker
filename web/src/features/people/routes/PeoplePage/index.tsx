import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslations } from "use-intl";
import { LoadError } from "../../../../ui/LoadError";
import { PageTitle } from "../../../../ui/PageTitle";
import { Skeleton } from "../../../../ui/Skeleton";
import { InviteList } from "../../components/InviteList";
import { NewInvite } from "../../components/NewInvite";
import { UserList } from "../../components/UserList";
import { invitesQuery, usersQuery } from "../../queries";
import styles from "./index.module.css";

/** A read's data through `show`, or its skeleton, or its error with a retry. */
function Loaded<T>({
  read,
  show,
}: {
  read: UseQueryResult<T>;
  show: (data: T) => ReactNode;
}) {
  const t = useTranslations();
  if (read.data) return show(read.data);
  if (read.isError)
    return (
      <LoadError
        message={t("errors.loadError")}
        retryLabel={t("people.retry")}
        onRetry={() => {
          void read.refetch();
        }}
      />
    );
  return <Skeleton className={styles.skeleton} />;
}

/** The admin's people: every account, and the invites for new ones. */
export function PeoplePage() {
  const t = useTranslations("people");
  const users = useQuery(usersQuery);
  const invites = useQuery(invitesQuery);
  return (
    <section className={styles.page} aria-labelledby="people-title">
      <PageTitle id="people-title">{t("title")}</PageTitle>
      <section className={styles.section} aria-labelledby="users-title">
        <h2 id="users-title" tabIndex={-1}>
          {t("users")}
        </h2>
        <Loaded
          read={users}
          show={(data) => <UserList users={data} headingId="users-title" />}
        />
      </section>
      <section className={styles.section} aria-labelledby="invites-title">
        <h2 id="invites-title">{t("invites")}</h2>
        <p>{t("invitesIntro")}</p>
        <NewInvite />
        <h3 id="pending-title" tabIndex={-1}>
          {t("pending")}
        </h3>
        <Loaded
          read={invites}
          show={(data) => (
            <InviteList invites={data} headingId="pending-title" />
          )}
        />
      </section>
    </section>
  );
}

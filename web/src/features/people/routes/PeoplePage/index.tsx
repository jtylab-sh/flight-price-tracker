import { useQuery } from "@tanstack/react-query";
import { useTranslations } from "use-intl";
import { Loaded } from "../../../../ui/Loaded";
import { PageTitle } from "../../../../ui/PageTitle";
import { Section } from "../../../../ui/Section";
import { InviteList } from "../../components/InviteList";
import { NewInvite } from "../../components/NewInvite";
import { UserList } from "../../components/UserList";
import { invitesQuery, usersQuery } from "../../queries";
import styles from "./index.module.css";

/** The admin's people: every account, and the invites for new ones. */
export function PeoplePage() {
  const t = useTranslations("people");
  const users = useQuery(usersQuery);
  const invites = useQuery(invitesQuery);
  return (
    <section className={styles.page} aria-labelledby="people-title">
      <PageTitle id="people-title">{t("title")}</PageTitle>
      <Section
        title={t("users")}
        titleId="users-title"
        isFocusable
        className={styles.section}
      >
        <Loaded read={users} skeleton={styles.skeleton}>
          {(data) => <UserList users={data} headingId="users-title" />}
        </Loaded>
      </Section>
      <Section
        title={t("invites")}
        titleId="invites-title"
        className={styles.section}
      >
        <p>{t("invitesIntro")}</p>
        <NewInvite />
        <h3 id="pending-title" tabIndex={-1}>
          {t("pending")}
        </h3>
        <Loaded read={invites} skeleton={styles.skeleton}>
          {(data) => <InviteList invites={data} headingId="pending-title" />}
        </Loaded>
      </Section>
    </section>
  );
}

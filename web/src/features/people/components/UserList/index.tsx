import { useState } from "react";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { useUser } from "../../../../app/session/authStatus";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Row, Rows } from "../../../../ui/Rows";
import { Status } from "../../../../ui/Status";
import { useRemoveUser } from "../../mutations";
import styles from "./index.module.css";

type Account = Schemas["Account"];

function RemoveUser({
  user: { id, username },
  onRemoved,
}: {
  user: Account;
  onRemoved: () => void;
}) {
  const t = useTranslations("people");
  const remove = useRemoveUser(id, onRemoved);
  return (
    <ConfirmDialog
      label={t("remove")}
      accessibleLabel={t("removeUser", { username })}
      title={t("removeTitle", { username })}
      body={t("removeBody")}
      confirmLabel={t("remove")}
      cancelLabel={t("cancel")}
      isPending={remove.isPending}
      error={remove.isError ? t("removeFailed") : null}
      onConfirm={() => {
        remove.mutate();
      }}
    />
  );
}

/**
 * Every account. The admin's own has no Remove: the first account is the
 * only admin there is, and the server refuses to remove the last one.
 */
export function UserList({
  users,
  headingId,
}: {
  users: readonly Account[];
  headingId: string;
}) {
  const t = useTranslations("people");
  const format = useFormat();
  const me = useUser();
  const [removed, setRemoved] = useState<Account | null>(null);
  return (
    <>
      <Rows
        label={t("users")}
        headingId={headingId}
        items={users}
        removed={removed?.id ?? null}
      >
        {(user) => {
          const since = t("since", {
            date: format.date(new Date(user.createdAt)),
          });
          const mine = user.id === me?.id;
          return (
            <Row
              key={user.id}
              title={
                <>
                  {user.username}
                  {user.isAdmin && (
                    <span className={styles.badge}>{t("admin")}</span>
                  )}
                </>
              }
              details={mine ? [since, t("lastAdmin")] : [since]}
              actions={
                !mine && (
                  <RemoveUser
                    user={user}
                    onRemoved={() => {
                      setRemoved(user);
                    }}
                  />
                )
              }
            />
          );
        }}
      </Rows>
      <Status>
        {removed && t("userRemoved", { username: removed.username })}
      </Status>
    </>
  );
}

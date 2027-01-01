import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { useUser } from "../../../../app/session/authStatus";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { ExternalLink } from "../../../../ui/ExternalLink";
import { listHint, type SafetyList } from "../../airlines";
import styles from "./index.module.css";

interface Props {
  lists: readonly SafetyList[];
  /** A save is under way: the boxes are held. */
  isPending: boolean;
  /** A list turned on or off. */
  onChange: (id: SafetyList["id"], on: boolean) => void;
}

/**
 * One box per official safety list, with its date, how many of its
 * airlines it leaves out and, for the admin, when the server last read it,
 * then a link to each official page. Nothing without lists.
 */
export function SafetyLists({ lists, isPending, onChange }: Props) {
  const t = useTranslations("airlines");
  const format = useFormat();
  const isAdmin = useUser()?.isAdmin ?? false;
  if (lists.length === 0) return null;
  const hint = (list: SafetyList) =>
    listHint(list, isAdmin)
      .map(({ date, ...part }) =>
        t(part.key, {
          ...part,
          date: format.date(date, { dateStyle: "long" }),
        }),
      )
      .join(" ");
  return (
    <>
      <Checkboxes
        legend={t("lists")}
        description={t("listsHint")}
        items={lists.map((list) => ({
          id: list.id,
          label: t(`listNames.${list.id}`),
          hint: hint(list),
        }))}
        value={lists.filter(({ on }) => on).map(({ id }) => id)}
        onChange={(chosen, id) => {
          onChange(id, chosen.includes(id));
        }}
        isDisabled={isPending}
      />
      <ul className={styles.links}>
        {lists.map(({ id, link }) => (
          <li key={id}>
            <ExternalLink href={link}>{t(`listLinks.${id}`)}</ExternalLink>
          </li>
        ))}
      </ul>
    </>
  );
}

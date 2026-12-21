import {
  Button,
  Tag,
  TagGroup,
  TagList,
  type Key,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { close } from "../../../../ui/icons";
import type { Airport } from "../../airports";
import styles from "./index.module.css";

interface Props {
  label: string;
  codes: readonly string[];
  /** Undefined while the list loads; chips then show the code alone. */
  byCode: Map<string, Airport> | undefined;
  onRemove: (codes: Set<Key>) => void;
}

/** The picked airports as chips; Delete, Backspace or the cross removes one. */
export function SelectedAirports({ label, codes, byCode, onRemove }: Props) {
  const t = useTranslations("airports");
  if (codes.length === 0) return null;
  const items = codes.map((code) => ({
    code,
    name: byCode?.get(code)?.name ?? "",
  }));

  return (
    <TagGroup
      aria-label={t("selected", { field: label })}
      onRemove={onRemove}
      className={styles.group}
    >
      <TagList items={items} className={styles.list}>
        {({ code, name }) => (
          <Tag id={code} textValue={`${code} ${name}`} className={styles.chip}>
            {code}
            <Button slot="remove" className={styles.remove}>
              <Icon path={close} />
            </Button>
          </Tag>
        )}
      </TagList>
    </TagGroup>
  );
}

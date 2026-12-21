import {
  Button,
  Label,
  ListBox,
  ListBoxItem,
  Select as AriaSelect,
  SelectValue,
} from "react-aria-components";
import { Icon } from "../Icon";
import { arrowDropDown } from "../icons";
import { Popover } from "../Popover";
import styles from "./index.module.css";

interface Props<T extends string> {
  label: string;
  items: readonly { id: T; label: string }[];
  selected: T;
  onSelect: (id: T) => void;
}

/** Material 3 outlined select with a visible label. */
export function Select<T extends string>({
  label,
  items,
  selected,
  onSelect,
}: Props<T>) {
  return (
    <AriaSelect
      className={styles.select}
      value={selected}
      onChange={(key) => {
        const item = items.find(({ id }) => id === key);
        if (item) onSelect(item.id);
      }}
    >
      <Label className={styles.label}>{label}</Label>
      <Button className={styles.field}>
        <SelectValue />
        <Icon path={arrowDropDown} />
      </Button>
      <Popover>
        <ListBox className={styles.list} items={items}>
          {(item) => (
            <ListBoxItem id={item.id} className={styles.item}>
              {item.label}
            </ListBoxItem>
          )}
        </ListBox>
      </Popover>
    </AriaSelect>
  );
}

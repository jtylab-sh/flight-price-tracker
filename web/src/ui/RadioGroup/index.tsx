import {
  FieldError,
  Label,
  RadioButton,
  RadioField,
  RadioGroup as AriaRadioGroup,
  Text,
} from "react-aria-components";
import styles from "./index.module.css";

export interface RadioItem<T extends string> {
  id: T;
  label: string;
  /** A line under the label, read with it. */
  hint?: string | null;
}

interface Props<T extends string> {
  label: string;
  items: readonly RadioItem<T>[];
  value: T;
  onChange: (value: T) => void;
  /** Why the choice is not accepted, under the group. */
  error?: string | null;
}

/** Material 3 radio buttons: one choice of a few, all in sight. */
export function RadioGroup<T extends string>({
  label,
  items,
  value,
  onChange,
  error = null,
}: Props<T>) {
  return (
    <AriaRadioGroup
      className={styles.group}
      value={value}
      onChange={(id) => {
        const item = items.find((each) => each.id === id);
        if (item) onChange(item.id);
      }}
      isInvalid={error !== null}
      validationBehavior="aria"
    >
      <Label className={styles.label}>{label}</Label>
      {items.map((item) => (
        <RadioField key={item.id} value={item.id}>
          <RadioButton className={styles.radio}>
            <span className={styles.circle} />
            {item.label}
          </RadioButton>
          {item.hint && (
            <Text slot="description" className={styles.hint}>
              {item.hint}
            </Text>
          )}
        </RadioField>
      ))}
      <FieldError className={styles.error}>{error}</FieldError>
    </AriaRadioGroup>
  );
}

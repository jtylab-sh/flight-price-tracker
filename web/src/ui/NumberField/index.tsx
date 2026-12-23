import {
  FieldError,
  Input,
  Label,
  NumberField as AriaNumberField,
  Text,
  type NumberFieldProps,
} from "react-aria-components";
import styles from "../TextField/index.module.css";

interface Props extends Omit<NumberFieldProps, "children" | "className"> {
  label: string;
  description?: string;
  /**
   * Why the number is not accepted, shown under the field; null for none. A
   * field that can say so keeps a number out of range as typed; without
   * this it moves to the nearest one allowed.
   */
  error?: string | null;
}

/**
 * Material 3 outlined number field; arrow keys step the value. It looks like
 * the TextField, so it shares its styles.
 */
export function NumberField({ label, description, error, ...props }: Props) {
  return (
    <AriaNumberField
      {...props}
      commitBehavior={error === undefined ? "snap" : "validate"}
      isInvalid={error != null}
      className={styles.field}
    >
      <Label className={styles.label}>{label}</Label>
      <Input className={styles.input} />
      {description && (
        <Text slot="description" className={styles.description}>
          {description}
        </Text>
      )}
      <FieldError className={styles.error}>{error}</FieldError>
    </AriaNumberField>
  );
}

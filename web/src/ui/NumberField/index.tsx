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
}

/**
 * Material 3 outlined number field; arrow keys step the value. It looks like
 * the TextField, so it shares its styles.
 */
export function NumberField({ label, description, ...props }: Props) {
  return (
    <AriaNumberField {...props} className={styles.field}>
      <Label className={styles.label}>{label}</Label>
      <Input className={styles.input} />
      {description && (
        <Text slot="description" className={styles.description}>
          {description}
        </Text>
      )}
      <FieldError className={styles.error} />
    </AriaNumberField>
  );
}

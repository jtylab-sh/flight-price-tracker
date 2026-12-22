import type { Ref } from "react";
import {
  FieldError,
  Input,
  Label,
  Text,
  TextField as AriaTextField,
  type TextFieldProps,
} from "react-aria-components";
import styles from "./index.module.css";

interface Props extends Omit<TextFieldProps, "children" | "className"> {
  label: string;
  /** Supporting text under the field; the error takes its place. */
  description?: string;
  placeholder?: string;
  inputRef?: Ref<HTMLInputElement>;
}

/** Material 3 outlined text field with a visible label and its error. */
export function TextField({
  label,
  description,
  placeholder,
  inputRef,
  ...props
}: Props) {
  return (
    <AriaTextField {...props} className={styles.field}>
      <Label className={styles.label}>{label}</Label>
      <Input
        ref={inputRef}
        className={styles.input}
        placeholder={placeholder}
      />
      {description && (
        <Text slot="description" className={styles.description}>
          {description}
        </Text>
      )}
      <FieldError className={styles.error} />
    </AriaTextField>
  );
}

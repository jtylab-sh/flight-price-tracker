import type { InputEvent } from "react";
import { Form as AriaForm, type FormProps } from "react-aria-components";
import styles from "./index.module.css";

/**
 * An error on screen follows the typing. React Aria checks again only on
 * the browser's `change`, when the field is left: the error would go as the
 * mouse goes down on the button below, which moves up from under it.
 */
const recheck = ({ target }: InputEvent) => {
  if (target instanceof HTMLElement && target.dataset.invalid)
    target.dispatchEvent(new Event("change"));
};

// The form passes it on, though its type does not list it.
const listeners = { onInput: recheck };

/**
 * A column of fields. Errors show after the first submit and update as the
 * user types; the first invalid field gets focus.
 */
export function Form(props: Omit<FormProps, "className">) {
  return <AriaForm {...props} {...listeners} className={styles.form} />;
}

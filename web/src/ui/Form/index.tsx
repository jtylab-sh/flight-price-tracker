import type { InputEvent, SubmitEvent } from "react";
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

/**
 * While a save runs its button is no submit button, and the browser still
 * sends a form of one field on Enter: not a second time.
 */
const sendOnce = (event: SubmitEvent) => {
  if (event.currentTarget.querySelector('[type="submit"]')) return;
  event.preventDefault();
  event.stopPropagation();
};

// The form passes them on, though its type does not list them.
const listeners = { onInput: recheck, onSubmitCapture: sendOnce };

/**
 * A column of fields. Errors show after the first submit and update as the
 * user types; the first invalid field gets focus.
 */
export function Form(props: Omit<FormProps, "className">) {
  return <AriaForm {...props} {...listeners} className={styles.form} />;
}

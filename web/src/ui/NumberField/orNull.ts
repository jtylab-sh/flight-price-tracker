/** A number field's value, null when it was emptied. */
export const orNull = (value: number) => (Number.isNaN(value) ? null : value);

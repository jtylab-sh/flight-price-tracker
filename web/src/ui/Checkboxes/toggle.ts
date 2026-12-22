/**
 * The value after one box is ticked or cleared: in the items' order whatever
 * the order of the clicks, and keeping values that are not among the items
 * (a choice a newer server added, say), so a save does not drop them.
 */
export function toggle<T extends string>(
  value: readonly T[],
  ids: readonly T[],
  item: T,
  on: boolean,
): T[] {
  const picked = on ? [...value, item] : value.filter((each) => each !== item);
  return [
    ...ids.filter((each) => picked.includes(each)),
    ...picked.filter((each) => !ids.includes(each)),
  ];
}

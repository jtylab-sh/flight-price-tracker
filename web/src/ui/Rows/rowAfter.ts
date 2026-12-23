interface Item {
  id: number;
}

/**
 * Where the focus goes once the row of `removed`, the thing the person
 * removed here, is out of the list: the index in `now` of the row that took
 * its place, -1 when none is left, or null while there is nothing to do.
 * A row that went for another reason (used or removed elsewhere) never
 * counts: the next key press would act on a row nobody chose.
 */
export function rowAfter(
  before: readonly Item[],
  now: readonly Item[],
  removed: number | null,
): number | null {
  const isRemoved = ({ id }: Item) => id === removed;
  const at = before.findIndex(isRemoved);
  if (at === -1 || now.some(isRemoved)) return null;
  return Math.min(at, now.length - 1);
}

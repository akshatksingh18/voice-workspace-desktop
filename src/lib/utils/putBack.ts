/**
 * A list with a removed entry back where it was, or null when one with the
 * same key was added since: the newer one stays.
 */
export const putBack = <T>(
  list: T[],
  item: T,
  index: number,
  key: (item: T) => string,
): T[] | null =>
  list.some((other) => key(other) === key(item))
    ? null
    : [...list.slice(0, index), item, ...list.slice(index)];

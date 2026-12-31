// `findLast` without asking the TypeScript config for ES2023.
export const findLastIndex = <T>(list: T[] | undefined, is: (x: T) => unknown): number => {
  for (let i = (list?.length ?? 0) - 1; i >= 0; i--) if (is(list![i]!)) return i;
  return -1;
};
export const findLast = <T>(list: T[] | undefined, is: (x: T) => unknown): T | undefined =>
  list?.[findLastIndex(list, is)];

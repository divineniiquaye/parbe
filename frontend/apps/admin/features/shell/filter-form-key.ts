export function filterFormKey(query: string, clears: number): string {
  return `${query}#${clears}`;
}

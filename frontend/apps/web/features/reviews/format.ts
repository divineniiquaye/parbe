/*
 * Words and numbers of the review surfaces (design-tokens.md §8.7). Nothing here reads the clock or
 * a locale database, so the server-rendered page and the client's "Show more" list agree.
 */

const MONTHS = [
  "JAN",
  "FEB",
  "MAR",
  "APR",
  "MAY",
  "JUN",
  "JUL",
  "AUG",
  "SEP",
  "OCT",
  "NOV",
  "DEC",
] as const;

export function stayMonthLabel(stayMonth: string): string {
  const match = /^(\d{4})-(\d{2})$/.exec(stayMonth);
  if (!match) return stayMonth;
  const month = MONTHS[Number(match[2]) - 1];
  return month ? `${month} ${match[1]}` : stayMonth;
}

export function averageLabel(average: number): string {
  return average.toFixed(1);
}

export function reviewWord(count: number): string {
  return count === 1 ? "review" : "reviews";
}

export function reviewsCountLabel(count: number): string {
  return `${count} ${reviewWord(count)}`;
}

export const REVIEW_CATEGORIES = [
  { key: "cleanliness", label: "Cleanliness" },
  { key: "accuracy", label: "Accuracy of the listing" },
  { key: "communication", label: "Communication" },
  { key: "location", label: "Location" },
  { key: "value", label: "Value" },
] as const;

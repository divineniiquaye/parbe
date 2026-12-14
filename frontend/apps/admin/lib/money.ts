/*
 * Money is an integer in minor units plus an ISO 4217 code (api.md §0). Never floats in storage;
 * this is the only place minor units become display text.
 */

export function formatMoney(minor: number, currency: string): string {
  try {
    const digits =
      new Intl.NumberFormat("en-US", { style: "currency", currency }).resolvedOptions()
        .maximumFractionDigits ?? 2;
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency,
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    }).format(minor / 10 ** digits);
  } catch {
    return `${(minor / 100).toFixed(2)} ${currency}`;
  }
}

export function parseMoneyInput(value: string, digits = 2): number | null {
  const trimmed = value.trim();
  if (trimmed === "") return null;
  const pattern = new RegExp(`^\\d+(\\.\\d{0,${digits}})?$`);
  if (!pattern.test(trimmed)) return null;
  const [whole = "0", fraction = ""] = trimmed.split(".");
  return Number(whole) * 10 ** digits + Number(fraction.padEnd(digits, "0"));
}

export function toMoneyInput(minor: number | null, digits = 2): string {
  if (minor === null) return "";
  return (minor / 10 ** digits).toFixed(digits);
}

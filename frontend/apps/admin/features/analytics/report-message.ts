/*
 * The sentence a failed analytics report shows (api.md §28, §34). Pure, so it is unit-tested, and the
 * page never crashes on an API refusal: a 400 is a sentence about the dates, not a stack trace.
 */

export function reportMessage(status: number, message: string): string {
  if (status === 403) return "Your role cannot read these reports.";
  if (status === 400) return "These dates could not be read. Choose another range.";
  return message.trim() || "The report could not be loaded. Try again.";
}

export function financeMessage(status: number, message: string): string {
  if (status === 403) return "Finance is for owners, admins and managers.";
  if (status === 400) return "Choose a period of up to 400 days.";
  return message.trim() || "The report could not be loaded. Try again.";
}

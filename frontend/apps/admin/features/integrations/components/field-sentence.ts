export function fieldSentence(label: string, reason: string): string {
  return `${label} ${reason.replace(/\.$/, "")}.`;
}

export function formatMoney(cents: number): string {
  return `US$${(cents / 100).toFixed(2)}`;
}

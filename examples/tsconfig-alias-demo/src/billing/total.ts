import { formatMoney } from "@shared/utils/format";

export function invoiceTotal(cents: number): string {
  return formatMoney(cents);
}

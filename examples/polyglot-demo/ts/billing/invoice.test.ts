import { createInvoice } from "./invoice";

export function smoke(): void {
  const inv = createInvoice({ id: "o1", userId: "u1" });
  if (!inv.orderId) throw new Error("missing order id");
}

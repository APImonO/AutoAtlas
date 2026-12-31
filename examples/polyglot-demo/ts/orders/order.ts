import { createInvoice, type Invoice } from "../billing/invoice";

export interface Order {
  id: string;
  userId: string;
}

export function placeOrder(order: Order): Invoice {
  return createInvoice(order);
}

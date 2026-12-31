import { getSession } from "../auth/session";
import type { Order } from "../orders/order";

export interface Invoice {
  orderId: string;
  userId: string;
}

export function createInvoice(order: Order): Invoice {
  return { orderId: order.id, userId: getSession(order.userId).userId };
}

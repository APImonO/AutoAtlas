import { getSession } from "../auth/internal/session";
import { err, ok, type Result } from "../shared/result";
import type { Order } from "../orders/order";

export interface Invoice {
  id: string;
  orderId: string;
  amountCents: number;
}

export function createInvoice(order: Order): Result<Invoice> {
  const session = getSession({
    sub: order.userId,
    exp: Math.floor(Date.now() / 1000) + 60,
  });
  if (!session) {
    return err("unauthenticated");
  }
  return ok({
    id: `inv_${order.id}`,
    orderId: order.id,
    amountCents: order.totalCents,
  });
}

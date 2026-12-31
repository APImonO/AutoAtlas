import { createInvoice, type Invoice } from "../billing/invoice";
import { ok, type Result } from "@/shared/result";
import { z } from "zod";

export const OrderSchema = z.object({
  id: z.string(),
  userId: z.string(),
  totalCents: z.number().int().nonnegative(),
});

export type Order = z.infer<typeof OrderSchema>;

export function placeOrder(order: Order): Result<Invoice> {
  return createInvoice(order);
}

export function parseOrder(input: unknown): Result<Order> {
  const parsed = OrderSchema.safeParse(input);
  if (!parsed.success) {
    return { ok: false, error: parsed.error.message };
  }
  return ok(parsed.data);
}

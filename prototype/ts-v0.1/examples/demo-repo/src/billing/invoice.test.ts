import { describe, expect, it } from "vitest";
import { createInvoice } from "./invoice";

describe("createInvoice", () => {
  it("creates an invoice for an order", () => {
    const result = createInvoice({ id: "o1", userId: "u1", totalCents: 1299 });
    expect(result.ok).toBe(true);
  });
});

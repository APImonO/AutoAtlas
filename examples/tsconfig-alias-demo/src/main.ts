import { invoiceTotal } from "billing/total"; // baseUrl bare import -> src/billing/total.ts
import { formatMoney } from "@shared/utils/format"; // paths -> shared/utils/format.ts
import { cartTotal } from "@/cart"; // paths -> src/cart.ts

export const total = formatMoney(invoiceTotal(cartTotal));

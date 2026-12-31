import { cartTotal } from "@/cart"; // apps/web/features/cart.ts (nearest tsconfig), not root src/cart.ts
import { formatMoney } from "shared/format"; // nested baseUrl "." -> apps/web/shared/format.ts

export const homeTotal = formatMoney(cartTotal);

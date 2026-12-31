// Deliberately branch-heavy demo function to exercise the cyclomatic complexity gate.
export function classifyInvoice(
  amount: number,
  isBusiness: boolean,
  isPaid: boolean,
  region: string,
  late: boolean,
  credits: number,
  tax: number,
  discount: number,
  risky: boolean,
  approved: boolean,
): string {
  if (amount <= 0) return "invalid";
  if (isPaid && late) return "paid-late";
  if (isPaid && !late) return "paid";
  if (!isPaid && late && !approved) return "escalate";
  if (isBusiness && amount > 100000 && !risky) return "enterprise";
  if (isBusiness && amount > 100000 && risky) return "enterprise-review";
  if (isBusiness && amount > 10000) return "mid-market";
  if (isBusiness && amount > 1000) return "smb";
  if (isBusiness && amount <= 1000) return "startup";
  if (!isBusiness && amount > 50000) return "high-value-consumer";
  if (!isBusiness && amount > 5000) return "consumer-plus";
  if (!isBusiness && amount > 500) return "consumer";
  if (!isBusiness && amount > 50) return "consumer-small";
  if (!isBusiness && amount > 0) return "micro";
  if (credits > amount) return "credit";
  if (discount > 0.5) return "discounted";
  if (tax > 0.2) return "high-tax";
  if (region === "EU" || region === "UK") return "regulated";
  if (region === "US" && isBusiness) return "us-business";
  if (risky || (late && credits > 0)) return "manual-review";
  return "standard";
}

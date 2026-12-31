import { createHash } from "node:crypto";
import { z } from "zod";
import { magicReview } from "ai-magic-review";

export const ReviewSchema = z.object({
  score: z.number(),
  text: z.string(),
});

export function reviewDigest(text: string): string {
  return createHash("sha1").update(text).digest("hex");
}

export function runAiReview(text: string): unknown {
  return magicReview(text);
}

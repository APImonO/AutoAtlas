import { verifyToken, type TokenPayload } from "./token";

export interface Session {
  userId: string;
  expiresAt: number;
}

export function getSession(payload: TokenPayload): Session | null {
  if (!verifyToken(payload)) {
    return null;
  }
  return { userId: payload.sub, expiresAt: payload.exp * 1000 };
}

export interface TokenPayload {
  sub: string;
  exp: number;
}

export function verifyToken(payload: TokenPayload, now = Date.now()): boolean {
  return payload.exp * 1000 > now;
}

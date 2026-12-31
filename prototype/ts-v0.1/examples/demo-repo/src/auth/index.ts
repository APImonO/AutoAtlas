export { getSession as getAuthSession, type Session } from "./internal/session";

export interface AuthService {
  authenticate(token: { sub: string; exp: number }): { userId: string } | null;
}

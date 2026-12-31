export interface Session {
  userId: string;
}

export function getSession(userId: string): Session {
  return { userId };
}

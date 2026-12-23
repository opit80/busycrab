// Lifetime token ranks: the small badge on the card.
export const RANKS = [0, 1e8, 1e9, 1e10, 5e10, 2.5e11] as const;

export interface Rank {
  /** 0-5, also the index into Locale.ranks. */
  level: number;
  /** Tokens needed for the next rank, null at the top. */
  next: number | null;
  /** Progress towards it, 0-1. */
  progress: number;
}

export function rankOf(total: number): Rank {
  let level = 0;
  while (level + 1 < RANKS.length && total >= RANKS[level + 1]!) level++;
  const next = RANKS[level + 1] ?? null;
  const from = RANKS[level]!;
  return { level, next, progress: next ? (total - from) / (next - from) : 1 };
}

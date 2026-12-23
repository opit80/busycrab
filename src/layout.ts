// The desktop app's own arrangement: the order of its pages and where each block of them stands.
// The file keeps only what the user changed; anything unknown or missing falls back to the default.
export const PAGES = ["card", "animations", "stats", "settings"] as const;
export type PageId = (typeof PAGES)[number];
/** "side" is the column on the left, "hidden" is nowhere. */
export type Place = PageId | "side" | "hidden";

interface Kind {
  place: Place;
  /** Stays on its page and cannot be hidden: without it something could no longer be reached. */
  fixed?: true;
  /** Also fits the left column. */
  small?: true;
  /** May take half the width of a page, so two stand side by side. */
  halves?: true;
}

const KINDS = {
  status: { place: "side", small: true, halves: true },
  calendar: { place: "side", small: true },
  numbers: { place: "side", small: true, halves: true },
  rank: { place: "side", small: true, halves: true },
  preview: { place: "card" },
  lines: { place: "card" },
  tone: { place: "card", halves: true },
  look: { place: "card", halves: true },
  title: { place: "card", halves: true },
  own: { place: "card", halves: true },
  scenes: { place: "animations", fixed: true },
  daily: { place: "stats" },
  models: { place: "stats", small: true, halves: true },
  highlights: { place: "stats", small: true, halves: true },
  hours: { place: "stats", small: true, halves: true },
  week: { place: "stats", small: true, halves: true },
  general: { place: "settings", fixed: true },
  language: { place: "settings", fixed: true },
  doctor: { place: "settings", fixed: true },
} satisfies Record<string, Kind>;
export type BlockId = keyof typeof KINDS;

export interface Layout {
  pages: Array<{ id: PageId; shown: boolean }>;
  /** Blocks of one place stand in the order of this list. */
  blocks: Array<{ id: BlockId; place: Place; half: boolean }>;
}

export const kindOf = (id: BlockId): Kind => KINDS[id];
export const LAYOUT: Layout = {
  pages: PAGES.map((id) => ({ id, shown: true })),
  blocks: (Object.keys(KINDS) as BlockId[]).map((id) => ({ id, place: KINDS[id].place, half: false })),
};

/** Objects with a known id, the first of each, in the given order. */
function known<T extends string>(list: unknown, ids: readonly T[]): Array<{ id: T; [key: string]: unknown }> {
  const seen = new Set<unknown>();
  return (Array.isArray(list) ? list : []).filter((x) => x && typeof x === "object" && ids.includes(x.id) && !seen.has(x.id) && seen.add(x.id));
}

export function layoutOf(raw: unknown): Layout {
  const r = (raw ?? {}) as { pages?: unknown; blocks?: unknown };
  const pages = known(r.pages, PAGES).map((p) => ({ id: p.id, shown: p.shown !== false || p.id === "settings" }));
  const blocks = known(r.blocks, LAYOUT.blocks.map((b) => b.id)).map(({ id, place, half }) => {
    const kind = kindOf(id);
    const free = !kind.fixed && (place === "hidden" || (place === "side" ? kind.small : PAGES.includes(place as PageId)));
    return { id, place: free ? (place as Place) : kind.place, half: half === true && kind.halves === true };
  });
  // a page or block that is newer than the file
  for (const p of LAYOUT.pages) if (!pages.some((x) => x.id === p.id)) pages.push({ ...p });
  for (const b of LAYOUT.blocks) if (!blocks.some((x) => x.id === b.id)) blocks.push({ ...b });
  return { pages, blocks };
}

const inPlaces = (l: Layout): string => JSON.stringify([l.pages, [...PAGES, "side", "hidden"].map((p) => l.blocks.filter((b) => b.place === p))]);
/** Does it look different from the default? The order between two places means nothing. */
export const isCustom = (l: Layout): boolean => inPlaces(l) !== inPlaces(LAYOUT);

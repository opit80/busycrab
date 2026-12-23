// What the same usage would cost on the Claude API, in US dollars.
// Source: https://platform.claude.com/docs/en/about-claude/pricing (checked 2026-12-22).
// After changing a price, raise State.version in usage.ts so the history is counted again.

/** Dollars per million tokens: input, output, cache read. */
type Price = readonly [input: number, output: number, cacheRead: number];

const PRICES: Record<string, Price> = {
  "fable-5-2": [8, 40, 0.2],
  "fable-5-1": [10, 50, 0.25],
  "fable-5": [10, 50, 1],
  "opus-5-6": [4, 20, 0.2],
  "opus-5-5": [4, 20, 0.2],
  "opus-5": [5, 25, 0.5],
  "opus-4-8": [5, 25, 0.5],
  "opus-4-7": [5, 25, 0.5],
  "opus-4-6": [5, 25, 0.5],
  "opus-4-5": [5, 25, 0.5],
  "opus-4-1": [15, 75, 1.5],
  "opus-4": [15, 75, 1.5],
  "sonnet-5-6": [2, 10, 0.1],
  "sonnet-5-5": [2, 10, 0.1],
  "sonnet-5": [2, 10, 0.2],
  "sonnet-4-6": [3, 15, 0.3],
  "sonnet-4-5": [3, 15, 0.3],
  "sonnet-4": [3, 15, 0.3],
  "haiku-5-5": [0.1, 0.5, 0.01],
  "haiku-4-5": [1, 5, 0.1],
};
/** Haiku 5.5 with a prompt over 100,000 tokens, cache included. */
const LONG_HAIKU: Price = [0.5, 2.5, 0.05];
const WRITE_5M = 1.25;
const WRITE_1H = 2;
const FAST = 2;
const US_ONLY = 1.1;
const WEB_SEARCH = 0.01;

function priceOf(model: string, prompt: number): Price | null {
  // Mythos costs the same as the Fable of its version
  const m = model.match(/^claude-(fable|mythos|opus|sonnet|haiku)-(\d+)(?:-(\d{1,2}))?(?!\d)/);
  if (!m) return null;
  const family = m[1] === "mythos" ? "fable" : m[1]!;
  const id = [family, m[2], m[3]].filter(Boolean).join("-");
  if (id === "haiku-5-5" && prompt > 100_000) return LONG_HAIKU;
  // a model newer than this table: the newest known price of its family
  return PRICES[id] ?? Object.entries(PRICES).find(([k]) => k.startsWith(family))?.[1] ?? null;
}

const num = (v: unknown): number => (typeof v === "number" && v > 0 ? v : 0);

/** Cost of one response from its `usage`. Output is priced apart because it grows while a message streams. */
export function costOf(model: string, u: any): { input: number; perOutput: number } {
  const read = num(u.cache_read_input_tokens);
  const write = num(u.cache_creation_input_tokens);
  const hour = Math.min(write, num(u.cache_creation?.ephemeral_1h_input_tokens));
  const price = priceOf(model, num(u.input_tokens) + read + write);
  if (!price) return { input: 0, perOutput: 0 };
  const [input, output, cacheRead] = price;
  const k = ((u.speed === "fast" ? FAST : 1) * (u.inference_geo === "us" ? US_ONLY : 1)) / 1e6;
  const tokens = num(u.input_tokens) * input + read * cacheRead + (write - hour) * input * WRITE_5M + hour * input * WRITE_1H;
  return { input: tokens * k + num(u.server_tool_use?.web_search_requests) * WEB_SEARCH, perOutput: output * k };
}

// The Busycrab icon: a crab whose face is a command prompt.
import { n, svgDoc } from "./svg.ts";

const COLORS = {
  on: { top: "#ff8a5b", bottom: "#e5522d", crab: "#fff4ea", ink: "#2a1510" },
  /** The card is not on Discord. */
  off: { top: "#7d7a76", bottom: "#5b5855", crab: "#d9d6d1", ink: "#2e2c2a" },
};

/** A round claw that opens towards `dir` (degrees, -90 is up). */
function claw(x: number, y: number, r: number, dir: number, open: number, edge: number): string {
  const at = (deg: number, q: number) => `${n(x + q * Math.cos((deg * Math.PI) / 180))} ${n(y + q * Math.sin((deg * Math.PI) / 180))}`;
  return `<path d="M${at(dir, -r * 0.12)}L${at(dir + open, r)}A${r} ${r} 0 1 1 ${at(dir - open, r)}Z" stroke-width="${edge}"/>`;
}

const both = (half: string): string => `${half}<g transform="translate(256 0) scale(-1 1)">${half}</g>`;

/** Up to 32 pixels the legs and thin lines would blur, so the small drawing has fewer and thicker parts. */
export function iconSvg(size: number, state: keyof typeof COLORS = "on", small = size <= 32): string {
  const c = COLORS[state];
  const line = (d: string, w: number) => `<path d="${d}" fill="none" stroke-width="${w}"/>`;
  const crab = small
    ? both(line("M62 160Q30 150 40 112", 24) + claw(54, 72, 34, -62, 30, 10)) + `<rect x="44" y="104" width="168" height="116" rx="40" stroke="none"/>`
    : both(line("M66 160Q34 150 40 112", 18) + claw(48, 80, 30, -64, 26, 9) + line("M90 204L82 226", 17)) + `<rect x="54" y="106" width="148" height="104" rx="38" stroke="none"/>`;
  const prompt = small ? line("M82 136L110 162L82 188", 23) + line("M134 188L174 188", 23) : line("M88 137L111 157L88 177", 16) + line("M130 177L168 177", 16);
  const tile = small ? `<rect width="256" height="256" rx="58" fill="url(#t)"/>` : `<rect x="8" y="8" width="240" height="240" rx="58" fill="url(#t)"/>`;
  const round = `stroke-linecap="round" stroke-linejoin="round"`;
  return svgDoc(size, `<defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c.top}"/><stop offset="1" stop-color="${c.bottom}"/></linearGradient></defs>${tile}<g fill="${c.crab}" stroke="${c.crab}" ${round}>${crab}</g><g stroke="${c.ink}" ${round}>${prompt}</g>`);
}

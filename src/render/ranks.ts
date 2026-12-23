// Small rank badges for the corner of the card, readable at about 28 px.
import { spark } from "./scenes.ts";
import { circle, starPath, path, svgDoc } from "./svg.ts";

const TIERS: Array<{ ring: string; fill: string; mark: string }> = [
  { ring: "#8f8b80", fill: "#33322f", mark: "#e8e4d8" },
  { ring: "#c98a5b", fill: "#5a3420", mark: "#ffdcc2" },
  { ring: "#7fb2d9", fill: "#1f3d57", mark: "#dcefff" },
  { ring: "#e3b341", fill: "#6b4a0c", mark: "#fff0c2" },
  { ring: "#a58bf0", fill: "#3b2a78", mark: "#ece4ff" },
  { ring: "#ff9d7a", fill: "#b4452a", mark: "#ffffff" },
];

/** Colour names the tier; the top two also get a starred rim, so rank does not rest on colour alone. */
export function rankSvg(level: number, size = 256): string {
  const t = TIERS[level]!;
  const rim = level >= 4 ? path(starPath(level === 4 ? 8 : 12, 126, level === 4 ? 104 : 108), t.ring, 'transform="translate(128 128)" stroke-linejoin="round"') : circle(128, 128, 122, t.ring);
  return svgDoc(size, rim + circle(128, 128, 98, t.fill) + spark(128, 128, 128, 0, t.mark));
}

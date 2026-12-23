// Renders every picture into art/ (needs ffmpeg): node scripts/build-art.ts [--only id,id] [--theme night] [--size 256] [--jobs 8]
import { mkdirSync, statSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { encodeGif, svgToPng } from "../src/render/encode.ts";
import { RANKS } from "../src/rank.ts";
import { rankSvg } from "../src/render/ranks.ts";
import { ALL_ART, artPath, badgeSvg, COSTUMES, hasCostume, renderFrame, THEMES, timing } from "../src/render/scenes.ts";

const { values: v } = parseArgs({ options: { only: { type: "string" }, theme: { type: "string" }, size: { type: "string", default: "256" }, jobs: { type: "string", default: String(Math.max(2, Math.min(8, cpus().length - 4))) } } });
const out = fileURLToPath(new URL("../art/", import.meta.url));
const size = Number(v.size);
const queue = THEMES.filter((t) => !v.theme || v.theme === t).flatMap((theme) =>
  ALL_ART.filter((id) => !v.only || v.only.split(",").includes(id)).flatMap((id) => [null, ...(hasCostume(id) ? COSTUMES : [])].map((costume) => ({ theme, id, costume }))),
);
for (const t of THEMES) mkdirSync(out + t, { recursive: true });
let total = 0;
let max = 0;
const count = queue.length;
await Promise.all(
  Array.from({ length: Number(v.jobs) }, async () => {
    for (let j = queue.shift(); j; j = queue.shift()) {
      const { theme, id, costume } = j;
      const { seconds, fps } = timing(id);
      const frames = Math.round(seconds * fps);
      const file = out + artPath(id, theme, costume);
      await encodeGif(frames, (i) => renderFrame(id, i / frames, size, theme, costume), { size, fps, out: file, maxColors: 255 });
      const b = statSync(file).size;
      total += b;
      max = Math.max(max, b);
    }
  }),
);
writeFileSync(`${out}badge.png`, await svgToPng(badgeSvg(), 256));
for (const level of RANKS.keys()) writeFileSync(`${out}rank-${level}.png`, await svgToPng(rankSvg(level), 256));
console.log(`${count} pictures, ${(total / 2 ** 20).toFixed(1)} MB, largest ${(max / 1024).toFixed(0)} KB`);

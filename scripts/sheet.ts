// Contact sheet of every scene: node scripts/sheet.ts <out.png> [phase] [tile size] [theme] [costume]
import { writeFileSync } from "node:fs";
import type { Costume } from "../src/render/clawd.ts";
import { svgToPng } from "../src/render/encode.ts";
import { ALL_ART, renderFrame, type Theme } from "../src/render/scenes.ts";
const [out = "sheet.png", ph = "0.3", px = "200", theme = "day", costume = ""] = process.argv.slice(2);
const S = Number(px), C = 10, R = Math.ceil(ALL_ART.length / C);
const body = ALL_ART.map((id, i) =>
  renderFrame(id, Number(ph), S, theme as Theme, (costume || null) as Costume | null).replace(/id="(\w+)"/g, `id="$1_${i}"`).replace(/url\(#(\w+)\)/g, `url(#$1_${i})`).replace("<svg ", `<svg x="${(i % C) * S}" y="${Math.floor(i / C) * S}" `),
).join("");
writeFileSync(out, await svgToPng(`<svg xmlns="http://www.w3.org/2000/svg" width="${C * S}" height="${R * S}" viewBox="0 0 ${C * S} ${R * S}">${body}</svg>`, C * S));

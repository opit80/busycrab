// Draws the icons in tray/ from src/render/icon.ts. Only needed after changing the drawing.
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { svgToPng } from "../src/render/encode.ts";
import { iconSvg } from "../src/render/icon.ts";

const dir = fileURLToPath(new URL("../tray/", import.meta.url));
/** A .ico with one PNG per size, so Windows never has to scale the icon itself. */
async function ico(state: "on" | "off"): Promise<Buffer> {
  const sizes = [16, 20, 24, 28, 32, 40, 48, 64, 256];
  const pngs = await Promise.all(sizes.map((size) => svgToPng(iconSvg(size, state), size)));
  const head = Buffer.alloc(6 + 16 * sizes.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(sizes.length, 4);
  let offset = head.length;
  pngs.forEach((png, i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(sizes[i]! % 256, at); // 0 stands for 256
    head.writeUInt8(sizes[i]! % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });
  return Buffer.concat([head, ...pngs]);
}
writeFileSync(`${dir}busycrab.ico`, await ico("on"));
writeFileSync(`${dir}off.ico`, await ico("off"));
// the popup shows it while there is no animation
writeFileSync(`${dir}icon.png`, await svgToPng(iconSvg(256), 256));

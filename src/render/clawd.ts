// Clawd, the Claude Code mascot. Origin (0,0) is the middle of the feet; about 130px wide at scale 1.

import { smooth } from "./motion.ts";
import { circle, clamp, ellipse, g, line, n, path, rect, softStarPath, stroke } from "./svg.ts";

export interface Skin {
  base: string;
  light: string;
  dark: string;
}

export const SKINS: Skin[] = [
  { base: "#e07b56", light: "#f19a76", dark: "#b9583a" }, // Clawd orange
  { base: "#6aa9f0", light: "#94c4ff", dark: "#3f7cc4" },
  { base: "#f2b84b", light: "#ffd47d", dark: "#c98a1f" },
  { base: "#5cc99a", light: "#8ce5bd", dark: "#379a70" },
  { base: "#e882ac", light: "#ffabcb", dark: "#bb5a84" },
  { base: "#a78bf0", light: "#c5b0ff", dark: "#7a5ec8" },
  { base: "#58c4cf", light: "#8be2ea", dark: "#33939d" },
];

export interface Pose {
  skin?: Skin;
  eyes?: "open" | "sleep" | "happy" | "focus" | "sad" | "wide" | "strain";
  blink?: number;
  lookX?: number;
  lookY?: number;
  /** Arm angle: 90 = sideways, 180 = up, 0 = down. */
  armL?: number;
  armR?: number;
  holdL?: string;
  holdR?: string;
  hat?: "nightcap" | "party" | "cap";
  /** Vertical scale; the width changes the other way so the area stays the same. */
  squash?: number;
  /** Body tilt in degrees over planted feet. */
  lean?: number;
  /** Body height over planted feet: negative crouches, positive stands on tiptoe. */
  lift?: number;
  /** Step phase; makes the legs walk. */
  walk?: number;
  /** Step length, negative walks to the left. */
  stride?: number;
  /** How far each foot is off the ground, left to right. */
  feet?: number[];
  /** Leg swing in the air, in degrees; the outer legs also splay. */
  dangle?: number;
  splay?: number;
  legs?: boolean;
  /** Follow-through of whatever sits on the head: tilt, lift-off and tip flop. */
  hatRot?: number;
  hatY?: number;
  flop?: number;
}

export interface Place {
  x: number;
  y: number;
  s?: number;
  rot?: number;
}

const INK = "#241512";

export type Costume = "opus" | "sonnet" | "haiku" | "fable";
let santa = false;
let costume: Costume | null = null;
/** Only the original orange Clawd wears the costume. In the snow theme costumes get a scarf, everyone else a Santa hat. */
export const dress = (c: Costume | null, snow: boolean): void => {
  costume = c;
  santa = snow;
};

export const W = 120;
export const H = 72;
export const LEG = 20;
export const TOP = H + LEG;
const ARM = 25;
const AW = 18;

function costumeHat(k: Costume, flop: number): string {
  const y = -TOP + 4;
  if (k === "opus") return g({ x: 0, y }, path("M-32 2L-39 -31L-18 -15L0 -40L18 -15L39 -31L32 2Z", "#ffc93c") + path("M-32 2L-39 -31L-18 -15L-9 2Z", "#ffe08a", `opacity="0.7"`) + rect(-33, -5, 66, 10, "#f0a92e", 4) + circle(-39, -33, 5, "#ff6f61") + circle(0, -42, 6, "#6aa9f0") + circle(39, -33, 5, "#5cc99a") + circle(0, 0, 3.6, "#ff6f61"));
  if (k === "sonnet") return g({ x: -8, y, rot: -8 }, ellipse(0, -11 + flop * 0.12, 47, 19 - flop * 0.12, "#5b63d6") + ellipse(-10, -17 + flop * 0.2, 28, 8, "#7f87f0") + rect(-30, -2, 60, 8, "#434aa8", 4) + line(4, -28 + flop * 0.24, 9 + flop * 0.1, -39 + flop * 0.24, "#434aa8", 6));
  if (k === "haiku") return g({ x: 0, y }, line(0, 2, 0, -20, "#3d8f5f", 6) + g({ y: -18, rot: -flop }, path("M0 0Q-34 -6 -36 -30Q-6 -32 0 0Z", "#5cc98a")) + g({ y: -18, rot: flop }, path("M0 0Q30 -2 36 -24Q8 -32 0 0Z", "#7fe0a6")));
  const f = flop * 0.35;
  return g({ x: 4, y, rot: 6 }, path(`M-32 0Q-12 -34 ${n(16 + f)} ${n(-62 + Math.abs(f))}Q14 -30 32 0Z`, "#3f58c9") + path(`M-20 -8Q-6 -32 ${n(14 + f)} ${n(-56 + Math.abs(f))}Q4 -30 2 -4Z`, "#6c86ff", `opacity="0.6"`) + ellipse(0, 0, 54, 9, "#2f43a3") + g({ x: 4, y: -22 }, path(softStarPath(9, 4.2), "#ffd66b")));
}

function scarf(swing: number): string {
  const y = -LEG - 13;
  let o = g({ x: 34, y: y + 6, rot: -6 + swing }, rect(-9, 0, 18, 30, "#c92f35", 3) + rect(-9, 9, 18, 6, "#ffffff") + rect(-9, 21, 18, 6, "#ffffff"));
  o += rect(-W / 2 - 3, y - 7, W + 6, 16, "#e23d3d", 7);
  for (let i = 0; i < 5; i++) o += rect(-W / 2 + 8 + i * 24, y - 7, 9, 16, "#ffffff");
  return o;
}

const santaHat = (flop: number): string => {
  const f = flop * 0.4;
  return g({ x: 8, y: -TOP + 4, rot: 6 }, path(`M-38 0Q-22 -46 26 -42Q50 ${n(-36 + f)} 52 ${n(-12 + f)}Q34 -26 34 0Z`, "#e23d3d") + path("M-24 -12Q-12 -38 26 -38Q2 -28 -4 -6Z", "#ff7468", `opacity="0.6"`) + rect(-44, -7, 88, 15, "#ffffff", 7.5) + circle(53, -8 + f, 10, "#ffffff"));
};

function hat(kind: NonNullable<Pose["hat"]>, flop: number): string {
  if (kind === "nightcap") {
    const x = n(34 - Math.abs(flop) * 0.15);
    const y = n(-30 + flop * 0.6);
    return g(
      { x: 26, y: -TOP + 3, rot: 12 },
      path(`M-30 0Q-14 -46 ${x} ${y}Q16 -20 30 0Z`, "#6c86ff") +
        path(`M-16 -18Q-2 -36 ${x} ${y}Q14 -26 6 -8Z`, "#8fa3ff", `opacity="0.7"`) +
        rect(-34, -5, 68, 13, "#f3efff", 6.5) +
        circle(36, -29 + flop * 0.65, 8.5, "#ffffff"),
    );
  }
  if (kind === "party") {
    return g(
      { x: 18, y: -TOP + 3, rot: 12 },
      path("M-23 0L0 -50L23 0Z", "#5b7cff") +
        path("M-15 -17L9 -30M-21 -3L16 -16", "none", `stroke="#ffd66b" stroke-width="6" stroke-linecap="round"`) +
        circle(0, -51 + flop * 0.15, 8, "#ffd66b"),
    );
  }
  // hard hat
  return g({ x: 0, y: -TOP + 4 }, path("M-44 0Q-44 -32 0 -32Q44 -32 44 0Z", "#ffd257") + rect(-9, -36, 18, 32, "#ffe08a", 6) + rect(-54, -5, 108, 11, "#f0b429", 5.5));
}

/** Raised arms reach a little further, otherwise they would hide beside the wide body. */
const reach = (deg: number): number => ARM + 9 * smooth(clamp((deg - 100) / 40));

function arm(side: -1 | 1, deg: number): { rot: number; len: number; hx: number; hy: number } {
  const len = reach(deg);
  const rot = -side * deg;
  const r = (rot * Math.PI) / 180;
  const sx = side * (W / 2 - 5);
  const sy = -LEG - H * 0.46;
  return { rot, len, hx: sx - len * Math.sin(r), hy: sy + len * Math.cos(r) };
}

/** Where a hand ends up on the canvas, so props can be attached to it. */
export function handAt(at: Place, pose: Pose, side: -1 | 1): { x: number; y: number } {
  const a = arm(side, (side < 0 ? pose.armL : pose.armR) ?? 82);
  const turn = (x: number, y: number, deg: number): [number, number] => {
    const r = (deg * Math.PI) / 180;
    return [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)];
  };
  const [lx, ly] = turn(a.hx, a.hy + LEG, pose.lean ?? 0);
  const q = pose.squash ?? 1;
  const s = at.s ?? 1;
  const [x, y] = turn((lx * s) / q, (ly - LEG - (pose.lift ?? 0)) * s * q, at.rot ?? 0);
  return { x: at.x + x, y: at.y + y };
}

/** A hand drawn on top of a prop that is not part of the character. */
export const paw = (x: number, y: number, s = 1, rot = 0, skin: Skin = SKINS[0]!): string => g({ x, y, rot, sx: s }, rect(-9, -8, 18, 16, skin.base, 5) + rect(-9, 3, 18, 5, skin.dark, 3, `opacity="0.35"`));

function legs(pose: Pose, c: Skin): string {
  let out = "";
  const lift = pose.lift ?? 0;
  const top = -LEG - 12 - lift;
  [-46, -24, 10, 32].forEach((x, i) => {
    let up = pose.feet?.[i] ?? 0;
    let dx = 0;
    if (pose.walk !== undefined) {
      const a = (pose.walk + (i % 2) * 0.5) * Math.PI * 2;
      up += Math.max(0, Math.sin(a)) * 8;
      dx = -Math.cos(a) * (pose.stride ?? 4);
    }
    const rot = (pose.dangle ?? 0) + (pose.splay ?? 0) * [1, 0.4, -0.4, -1][i]!;
    out += g({ x: x + 7 + dx, y: top, rot }, rect(-7, 0, 14, Math.max(8, -top - up), c.dark, 3));
  });
  return out;
}

export function clawd(at: Place, pose: Pose = {}): string {
  const c = pose.skin ?? SKINS[0]!;
  const q = pose.squash ?? 1;
  const s = at.s ?? 1;
  let out = "";

  const L = arm(-1, pose.armL ?? 82);
  const R = arm(1, pose.armR ?? 82);
  for (const [side, a] of [[-1, L], [1, R]] as const) {
    out += g({ x: side * (W / 2 - 5), y: -LEG - H * 0.46, rot: a.rot }, rect(-AW / 2, -4, AW, a.len + 8, c.base, 4) + rect(-AW / 2, a.len - 3, AW, 7, c.dark, 3, `opacity="0.35"`));
  }

  // body
  out += rect(-W / 2, -TOP, W, H, c.base, 7);
  out += rect(-W / 2, -TOP, W, 11, c.light, 7) + rect(-W / 2, -TOP + 6, W, 5, c.base);
  out += path(`M${-W / 2} ${-LEG - 12}H${W / 2}V${-LEG - 7}Q${W / 2} ${-LEG} ${W / 2 - 7} ${-LEG}H${-W / 2 + 7}Q${-W / 2} ${-LEG} ${-W / 2} ${-LEG - 7}Z`, c.dark, `opacity="0.45"`);

  // face
  const lx = (pose.lookX ?? 0) * 7;
  const ly = (pose.lookY ?? 0) * 6;
  const ey = -TOP + 31 + ly;
  const mode = pose.eyes ?? "open";
  for (const side of [-1, 1]) {
    const x = side * 27 + lx;
    if (mode === "sleep") out += stroke(`M${n(x - 9)} ${n(ey)}Q${n(x)} ${n(ey + 9)} ${n(x + 9)} ${n(ey)}`, INK, 5);
    else if (mode === "happy") out += stroke(`M${n(x - 9)} ${n(ey + 5)}L${n(x)} ${n(ey - 5)}L${n(x + 9)} ${n(ey + 5)}`, INK, 5.5);
    else if (mode === "strain") out += stroke(`M${n(x + side * 8)} ${n(ey - 8)}L${n(x - side * 6)} ${n(ey)}L${n(x + side * 8)} ${n(ey + 8)}`, INK, 5.5);
    else {
      const h = (mode === "focus" ? 15 : mode === "wide" ? 28 : 23) * (1 - (pose.blink ?? 0) * 0.86);
      const w = mode === "wide" ? 14 : 12;
      out += rect(x - w / 2, ey - h / 2, w, h, INK, 2.5);
      if (h > 10) out += rect(x - 3.5, ey - h / 2 + 3, 4.5, 4.5, "#ffffff", 1.2, `opacity="0.92"`);
      if (mode === "sad") out += stroke(`M${n(x - side * 10)} ${n(ey - 19)}L${n(x + side * 9)} ${n(ey - 13)}`, INK, 4.5);
    }
    out += ellipse(side * 45 + lx * 0.6, ey + 17, 7, 4, "#ff8f8f", `opacity="0.5"`);
  }

  const flop = pose.flop ?? 0;
  const mine = costume && c === SKINS[0];
  const top = mine && !pose.hat ? costumeHat(costume!, flop) : santa ? santaHat(flop) : pose.hat ? hat(pose.hat, flop) : "";
  if (top) out += `<g transform="translate(0 ${n(pose.hatY ?? 0)}) rotate(${n(pose.hatRot ?? 0)} 0 ${-TOP + 4})">${top}</g>`;
  if (mine && !pose.hat && santa) out += scarf((pose.hatRot ?? 0) * 1.6 + flop * 0.5);

  for (const [a, held] of [[L, pose.holdL], [R, pose.holdR]] as const) {
    if (held) out += g({ x: a.hx, y: a.hy }, held + rect(-9, -8, 18, 16, c.base, 5));
  }

  const lean = pose.lean ?? 0;
  const lift = pose.lift ?? 0;
  if (lean || lift) out = `<g transform="translate(0 ${n(-LEG - lift)}) rotate(${n(lean)}) translate(0 ${LEG})">${out}</g>`;
  if (pose.legs !== false) out = legs(pose, c) + out;
  return g({ x: at.x, y: at.y, rot: at.rot ?? 0, sx: s / q, sy: s * q }, out);
}

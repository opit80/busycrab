// Every state must read at a glance: its own colour, a big Clawd, one clear prop and one clear action.
// t in [0,1) is the loop phase; all motion is periodic, so the GIF loops without a seam.

import { clawd, type Costume, dress, handAt, paw, type Pose, SKINS, TOP } from "./clawd.ts";
import { spark } from "./logo.ts";
import { arc, back, drop, during, fling, hop, type Key, keys, kick, linear, smooth, span, track, wobble, wrap } from "./motion.ts";
import { blinkAt, circle, clamp, ellipse, g, lerp, line, n, path, rect, softStarPath, sparklePath, stroke, svgDoc, TAU, wave, wave01 } from "./svg.ts";

export const SCENES = ["idle", "thinking", "writing", "coding", "terminal", "testing", "building", "installing", "reading", "web", "shipping", "tools", "waiting", "done", "error", "record", "streak"] as const;
export type Scene = (typeof SCENES)[number];
export const TEAM_MAX = 12;
export const MULTI_MAX = 6;

export { spark };

const twinkle = (x: number, y: number, r: number, color = "#ffffff", o = 1) => (r <= 0.1 ? "" : g({ x, y }, path(sparklePath(r), color), `opacity="${n(o)}"`));

interface Mood {
  inner: string;
  outer: string;
  ray?: number;
  /** Rays turn. Only for celebrations: it repaints the whole frame, which is heavy in a GIF. */
  spin?: boolean;
  floor?: string;
}
const RAYS = 10;

export const THEMES = ["day", "morning", "night", "snow"] as const;
export type Theme = (typeof THEMES)[number];
let theme: Theme = "day";
/** Length of the current loop in seconds, so reflexes (blinks, follow-through) last the same in every scene. */
let sec = 3;

/** Scenes with room for a coffee mug, and where it stands. */
const COFFEE: Record<string, number> = { coding: 206, terminal: 8, thinking: 206, writing: 206, tools: 206, waiting: 206 };

function mix(a: string, b: string, k: number): string {
  const p = (h: string, i: number) => parseInt(h.slice(1 + i * 2, 3 + i * 2), 16);
  return "#" + [0, 1, 2].map((i) => Math.round(p(a, i) + (p(b, i) - p(a, i)) * k).toString(16).padStart(2, "0")).join("");
}

/** A theme tints the scene colour instead of replacing it, so states stay distinct at night too. */
function tint(m: Mood): Mood {
  if (theme === "night") return { ...m, inner: mix(m.inner, "#27336e", 0.55), outer: mix(m.outer, "#070b24", 0.7), ray: 0, floor: m.floor && mix(m.floor, "#161d47", 0.6) };
  if (theme === "morning") return { ...m, inner: mix(m.inner, "#fff6d8", 0.3), outer: mix(m.outer, m.inner, 0.55), ray: Math.max(0.13, m.ray ?? 0), floor: m.floor && mix(m.floor, m.inner, 0.35) };
  if (theme === "snow") return { ...m, floor: m.floor && "#f2f8ff" };
  return m;
}

function foreground(id: string, t: number): string {
  let o = "";
  if (theme === "snow")
    for (let i = 0; i < 22; i++) {
      const k = (t + ((i * 37) % 100) / 100) % 1;
      o += circle(((i * 59) % 250) + 5 + 9 * Math.sin((k + i / 7) * TAU), -10 + k * 276, 2.6 + (i % 4), "#ffffff", `opacity="${n(0.65 + (i % 3) * 0.15)}"`);
    }
  if (theme === "morning" && COFFEE[id] !== undefined) {
    const x0 = COFFEE[id]!;
    o += rect(x0, 202, 32, 32, "#ffffff", 7) + rect(x0, 202, 32, 9, "#8a5a3c", 4) + stroke(`M${x0 + 32} 209Q${x0 + 45} 211 ${x0 + 42} 221Q${x0 + 39} 228 ${x0 + 31} 226`, "#ffffff", 6) + spark(x0 + 16, 222, 15);
    for (let i = 0; i < 3; i++) {
      const k = (t + i / 3) % 1;
      const x = x0 + 7 + i * 9;
      o += stroke(`M${x} ${n(196 - k * 26)}q5 -6 0 -12q-5 -6 0 -12`, "#ffffff", 4, `opacity="${n(0.8 * Math.sin(k * Math.PI))}"`);
    }
  }
  return o;
}

function stage(t: number, m: Mood, floorY = 214, sky = true): string {
  m = tint(m);
  let out =
    `<defs><radialGradient id="bg" gradientUnits="userSpaceOnUse" cx="128" cy="118" r="178"><stop offset="0" stop-color="${m.inner}"/><stop offset="1" stop-color="${m.outer}"/></radialGradient></defs>` +
    rect(0, 0, 256, 256, "url(#bg)");
  if (m.ray) {
    let d = "";
    const step = TAU / RAYS;
    for (let i = 0; i < RAYS; i++) {
      const a = (i + (m.spin ? t : 0.25)) * step;
      d += `M128 124L${n(128 + 240 * Math.cos(a))} ${n(124 + 240 * Math.sin(a))}L${n(128 + 240 * Math.cos(a + step / 2))} ${n(124 + 240 * Math.sin(a + step / 2))}Z`;
    }
    out += path(d, "#ffffff", `opacity="${m.ray}"`);
  }
  if (theme === "morning" && sky) out += circle(34, 36, 46, "#fff1b8", `opacity="0.22"`) + circle(34, 36, 33, "#fff1b8", `opacity="0.35"`) + circle(34, 36, 22, "#fff3c4");
  if (theme === "night" && sky) {
    const c = mix(m.inner, m.outer, 0.62);
    out += circle(36, 38, 19, "#ffe9ad") + circle(45, 32, 17, c);
    for (const [x, y, r, p] of [[214, 30, 7, 0], [160, 20, 5, 0.4], [238, 92, 5, 0.7], [16, 104, 4, 0.2], [92, 26, 4, 0.55]] as const) out += twinkle(x, y, r * (0.5 + 0.5 * wave01(t, 1, p)), "#dfe5ff");
  }
  if (m.floor) out += ellipse(128, floorY + 66, 210, 72, m.floor);
  return out;
}

// --- acting ------------------------------------------------------------------

const F = 216;

/** One moment of a performance. `y` is where the feet are. */
interface Act {
  x: number;
  y: number;
  s?: number;
  rot?: number;
  q?: number;
  lean?: number;
  lift?: number;
}
type Motion = (t: number) => Act;

const headX = (a: Act) => a.x + ((a.rot ?? 0) + (a.lean ?? 0)) * 1.6 * (a.s ?? 1);
const headY = (a: Act) => a.y - (TOP + (a.lift ?? 0)) * (a.s ?? 1) * (a.q ?? 1);

/** Draws Clawd in a motion. The hat, scarf and leaf trail behind by comparing with where the head was a moment ago. */
function perform(m: Motion, t: number, pose: Pose = {}): string {
  const now = m(t);
  const was = m(t - 0.1 / sec);
  const s = now.s ?? 1;
  const dx = (headX(was) - headX(now)) / s;
  const dy = (headY(was) - headY(now)) / s;
  return clawd(now, { squash: now.q, lean: now.lean, lift: now.lift, hatRot: clamp(dx * 0.55, -10, 10), hatY: clamp(dy * 0.55, -13, 1.5), flop: clamp(dy * 1.6, -34, 24), ...pose });
}

/** Contact shadow: shrinks and fades with height, spreads when the body squashes. */
const shadow = (x: number, y: number, w: number, h = 0, q = 1) => {
  const k = clamp(1 - h / 95, 0.3, 1);
  return ellipse(x, y, (w * k) / q, 7 * k, "#000000", `opacity="${n(0.28 * (0.4 + 0.6 * k))}"`);
};

/** Blinks of about a quarter second at the given phases. */
const blinks = (t: number, ...at: number[]) => at.reduce((b, a) => Math.max(b, blinkAt(t, a, 0.13 / sec)), 0);

// --- states --------------------------------------------------------------------

/** Asleep: a slow breath in, a hold, a long sigh that lets the Zs out and sinks into the cushion. */
function idle(t: number): string {
  let out = stage(t, { inner: "#3b4a86", outer: "#161c3d", floor: "#2b3568" }, 214, false);
  for (const [x, y, r, p] of [[222, 40, 7, 0], [128, 30, 5, 0.4], [232, 150, 5, 0.7], [22, 122, 4, 0.2], [172, 58, 4, 0.55]] as const) out += twinkle(x, y, r * (0.5 + 0.5 * wave01(t, 1, p)), "#dfe5ff");
  if (theme === "morning") out += circle(56, 52, 40, "#fff3c4", `opacity="0.4"`) + circle(56, 52, 28, "#fff3c4");
  else out += circle(62, 60, 31, "#ffe9ad") + circle(76, 51, 27, tint({ inner: "#303c70", outer: "#303c70" }).inner);
  const breath = (u: number) => keys(u, [[0, 0], [0.38, 1], [0.48, 1], [0.8, -0.12], [0.92, 0]]);
  const m: Motion = (u) => {
    const s = 1.06 + 0.02 * breath(u);
    const q = 0.88 + 0.11 * breath(u);
    // the belly stays on the cushion while the body swells
    return { x: 122, y: F - 19 - 5 * breath(u) + 20 * s * q, s, q, rot: keys(u, [[0.05, 1.5], [0.42, -1.5]]) };
  };
  const b = breath(t);
  out += shadow(122, F + 5, 80);
  out += g({ x: 122, y: F + 6, sx: 1.03 - 0.03 * b, sy: 0.88 + 0.12 * b }, rect(-78, -32, 156, 32, "#8c9bf0", 16) + rect(-78, -32, 156, 14, "#a7b4ff", 14));
  out += perform(m, t, { eyes: "sleep", armL: 34 + 9 * b, armR: 34 + 9 * b, legs: false, hat: "nightcap", flop: 14 - 26 * breath(t - 0.05) });
  for (let i = 0; i < 3; i++) {
    const k = span(t, 0.46 + i * 0.17, 0.6);
    if (k < 0) continue;
    const e = fling(k);
    out += g({ x: 194 + k * 34 + Math.sin(k * TAU) * 4, y: 122 - (0.2 * e + 0.8 * k) * 100, sx: 0.6 + k * 1.15, rot: 10 * Math.sin(k * TAU) }, stroke("M-7 -7H7L-7 7H7", "#ffffff", 4.4), `opacity="${n(Math.min(1, 2 * Math.sin(Math.PI * k)))}"`);
  }
  return out;
}

/** Follows a thought that drifts from side to side, scratches the head, taps a foot. */
function thinking(t: number): string {
  let out = stage(t, { inner: "#7a4a8c", outer: "#2e1840", ray: 0.05, floor: "#4d2c63" });
  const side = (u: number) => keys(u, [[0.03, -1], [0.3, -1], [0.5, 1], [0.8, 1], [0.99, -1]]);
  const p = side(t);
  const sx = 128 + 36 * p;
  const sy = 60 - 8 * (1 - p * p);
  // Claude's own "thinking" star
  const glow = 1 + 0.12 * Math.max(kick(t, 0.5, 0.2, 0.06), kick(t, 0.99, 0.2, 0.06));
  out += circle(sx, sy, 50 * glow, "#ffb38f", `opacity="0.14"`) + circle(sx, sy, 39 * glow, "#ffb38f", `opacity="0.18"`);
  out += spark(sx, sy, 72 * glow, 60 * p, "#ffb08c");
  // small thoughts pop up on the free side
  [[0.06, 60, -20], [0.14, 84, 14], [0.22, 62, 40], [0.54, -60, -20], [0.62, -84, 14], [0.7, -62, 40]].forEach(([at, dx, dy], i) => {
    const k = span(t, at!, 0.26);
    if (k >= 0) out += twinkle(128 + 1.24 * dx!, 60 + dy!, 11 * Math.sin(Math.PI * k), i % 2 ? "#ffe0a8" : "#ffffff");
  });
  const m: Motion = (u) => ({ x: 128, y: F, s: 1.04, lean: 5.5 * side(u - 0.02), lift: -5 * (1 - side(u) ** 2), q: 1 + 0.015 * wave(u, 2) });
  const scratch = during(t, 0.54, 0.78, 0.04);
  const tap = during(t, 0.05, 0.27, 0.03) * Math.max(0, wave(t, 10));
  out += shadow(128 + 3 * p, F + 3, 66);
  return out + perform(m, t, { lookX: 1.1 * side(t + 0.03), lookY: -0.85, blink: blinks(t, 0.4, 0.66, 0.9), armL: 58, armR: 66 + 76 * keys(t, [[0.45, 0], [0.54, 1], [0.78, 1], [0.88, 0]]) + 13 * scratch * wave(t, 14), feet: [7 * tap, 0, 0, 0] });
}

/** Really writes: the giant pencil's tip lays down the lines, Clawd shuffles along and hurries back, then sends it. */
function writing(t: number): string {
  let out = stage(t, { inner: "#fbf1e2", outer: "#e6cdb0", ray: 0.28, floor: "#dcbd9b" });
  const X = 90;
  const lines: Array<[number, number, number, number]> = [[0.05, 0.27, 128, 44], [0.33, 0.52, 104, 67], [0.58, 0.73, 74, 90]];
  const tipX = (u: number) => keys(u, [[0, X], [0.05, X], [0.27, X + 128, linear], [0.33, X], [0.52, X + 104, linear], [0.58, X], [0.73, X + 74, linear], [0.8, X + 104], [0.88, X + 104], [0.98, X]]);
  const tipY = (u: number) => keys(u, [[0, 44], [0.27, 44], [0.33, 67], [0.52, 67], [0.58, 90], [0.73, 90], [0.8, 76], [0.88, 76], [0.98, 44]]);
  const m: Motion = (u) => {
    const h = hop(u, 0.76, 0.2, 9, 0.1);
    return { x: 74 + 0.55 * (tipX(u - 0.01) - X), y: F - h.h, s: 0.94, q: h.q, lean: keys(u, [[0.05, -3], [0.26, 5], [0.31, -7], [0.35, -3], [0.51, 4], [0.56, -7], [0.6, -3], [0.72, 3], [0.8, 0], [0.86, 0], [0.92, -6]]) };
  };
  // speech bubble: gives a little jump when the message is sent
  const send = 1 + 0.07 * wobble(t, 0.86, 0.13, 1);
  let page = rect(-86, -49, 172, 98, "#ffffff", 22) + rect(-86, -49, 172, 98, "none", 22, `stroke="#e3c7a6" stroke-width="3"`);
  const gone = track(t, [[0, 0], [0.85, 0], [0.95, 1, drop]]);
  lines.forEach(([a, b, w, y], i) => {
    const k = t >= b ? 1 : clamp((t - a) / (b - a));
    if (k > 0 && gone < 1) page += rect(X - 154, y - 71 - 6 - 26 * gone, Math.max(12, w * k), 12, i === 0 ? "#e07b56" : "#d9c3aa", 6, gone ? `opacity="${n(1 - gone)}"` : "");
  });
  const act = m(t);
  out += shadow(act.x, F + 3, 60, F - act.y, act.q);
  out += g({ x: 154, y: 71, sx: send, sy: 2 - send }, path("M-22 44L-34 70L6 46Z", "#ffffff") + page);
  const busy = lines.reduce((s, [a, b]) => s + during(t, a, b, 0.02), 0);
  const proud = t > 0.76 && t < 0.93;
  const pose: Pose = { squash: act.q, lean: act.lean, eyes: proud ? "happy" : "open", lookX: clamp((tipX(t) - act.x) / 70, -0.6, 1), lookY: -1, blink: blinks(t, 0.3, 0.55, 0.95), armL: 34 + 60 * during(t, 0.76, 0.94), armR: 152 + 9 * busy * wave(t, 15), walk: act.x / 21, stride: 3 };
  out += perform(m, t, pose);
  const hand = handAt(act, pose, 1);
  const tx = tipX(t);
  const ty = tipY(t) + 4 * busy * wave(t, 15) + 4;
  const rot = (Math.atan2(hand.y - ty, hand.x - tx) * 180) / Math.PI - 90;
  out += g({ x: tx, y: ty, rot }, path("M0 0L-8 18H8Z", "#ffe6c4") + path("M0 0L-3.5 8H3.5Z", "#3a2b26") + rect(-8, 17, 16, 76, "#ffc24d", 2) + rect(-8, 17, 6, 76, "#ffd98a", 2) + rect(-8, 90, 16, 7, "#c9d3dc") + rect(-8, 96, 16, 13, "#f08a9b", 5));
  return out + paw(hand.x, hand.y, 0.94, rot);
}

const GLYPH: Record<string, string> = {
  brace: "M-3 -13Q-9 -13 -9 -7V-3Q-9 0 -13 0Q-9 0 -9 3V7Q-9 13 -3 13M3 -13Q9 -13 9 -7V-3Q9 0 13 0Q9 0 9 3V7Q9 13 3 13",
  tag: "M-6 -9L-15 0L-6 9M6 -9L15 0L6 9M3 -12L-3 12",
  semi: "M0 -6V-5M0 5Q1 10 -4 13",
  eq: "M-8 -9L0 0L-8 9M3 9H11",
};
const INKS = ["#9ff5d6", "#ffd98a", "#ffb394", "#a9d4ff", "#ffffff"];

/** Types in two bursts, winds up and slams Enter: the laptop jumps and the code flies out. */
function coding(t: number): string {
  let out = stage(t, { inner: "#1f8a86", outer: "#083438", ray: 0.05, floor: "#0f5054" });
  const HIT = 0.78;
  const kinds = ["tag", "brace", "eq", "tag", "brace"] as const;
  // single characters while typing
  [[0.06, -1], [0.16, 1], [0.3, -1], [0.42, 1]].forEach(([at, side], i) => {
    const k = span(t, at!, 0.34);
    if (k >= 0) out += g({ x: 128 + side! * (70 + 26 * fling(k)), y: 132 - 78 * fling(k), sx: 0.5 + 0.75 * fling(k), rot: side! * 14 * k }, stroke(GLYPH[kinds[i]!]!, INKS[i]!, 4.6), `opacity="${n(clamp(3 * (1 - k)))}"`);
  });
  // the burst
  kinds.forEach((kind, i) => {
    const k = span(t, HIT, 0.21);
    if (k < 0) return;
    const a = (-160 + i * 35) * (Math.PI / 180);
    const r = 60 + 52 * fling(k);
    out += g({ x: 128 + Math.cos(a) * r * 1.05, y: 138 + Math.sin(a) * r * 0.95, sx: 0.7 + 0.8 * fling(k), rot: (i - 2) * 16 * k }, stroke(GLYPH[kind]!, INKS[i]!, 4.6), `opacity="${n(clamp(3 * (1 - k)))}"`);
  });
  const typing = Math.max(during(t, 0.03, 0.27, 0.03), during(t, 0.34, 0.58, 0.03));
  const m: Motion = (u) => ({
    x: 128 + 1.5 * during(u, 0.03, 0.58, 0.04) * wave(u, 6),
    y: F - 26 + keys(u, [[0.02, 0], [0.58, 0], [0.7, -13], [0.75, -14], [HIT, 4, drop], [0.88, -3], [0.95, 0]]),
    s: 1.16,
    q: keys(u, [[0.02, 1], [0.58, 1], [0.63, 0.95], [0.72, 1.06], [0.75, 1.06], [HIT, 0.87, drop], [0.88, 1.03], [0.95, 1]]),
    rot: keys(u, [[0.02, 0], [0.15, -1.5], [0.27, 0], [0.45, 1.5], [0.58, 0], [0.7, -6], [0.75, -6.5], [HIT, 4, drop], [0.9, 0]]),
  });
  const beat = wave(t, 13);
  out += perform(m, t, {
    eyes: t > 0.62 && t < HIT + 0.02 ? "wide" : t >= HIT + 0.02 && t < 0.95 ? "happy" : "open",
    lookY: keys(t, [[0.03, 0.5], [0.27, 0.5], [0.3, -0.4], [0.33, 0.5], [0.58, 0.5], [0.68, 0], [0.75, 0], [0.8, 0.4]]),
    lookX: keys(t, [[0.02, -0.7], [0.14, 0.7, linear], [0.17, -0.7], [0.27, 0.7, linear], [0.34, -0.7], [0.46, 0.7, linear], [0.49, -0.7], [0.58, 0.7, linear], [0.68, 0.5], [0.78, 0], [0.95, 0]]),
    blink: blinks(t, 0.3, 0.6, 0.97),
    armL: 48 + 24 * typing * beat,
    armR: keys(t, [[0.02, 48], [0.58, 48], [0.7, 146], [0.75, 152], [HIT, 28, drop], [0.88, 56], [0.95, 48]]) - 24 * typing * beat,
    legs: false,
  });
  // laptop
  const bump = Math.abs(wobble(t, HIT, 0.2, 1)) * 14;
  const press = kick(t, HIT, 0.07);
  out += shadow(128, 237, 98, bump * 1.6);
  const lid = rect(-66, -91, 132, 82, "#c9d3dc", 11) + rect(-66, -91, 132, 82, "none", 11, `stroke="#eef4f8" stroke-width="3.5"`) + path("M-66 -21H66V-20Q66 -9 55 -9H-55Q-66 -9 -66 -20Z", "#98a6b3") + spark(0, -53, 40 * (1 + 0.35 * kick(t, HIT, 0.18)), 0, "#e07b56");
  return out + g({ x: 128, y: 239 - bump, rot: 1.8 * wobble(t, HIT, 0.2, 2), sx: 1 + 0.05 * press, sy: 1 - 0.07 * press }, lid + rect(-84, -12, 168, 12, "#e4ebf0", 6) + rect(-84, -6, 168, 6, "#a9b6c2", 3));
}

function screen(x: number, y: number, w: number, h: number, edge: string, body = "#0c1210"): string {
  return rect(x, y, w, h, body, 14) + path(`M${x} ${y + 24}V${y + 14}Q${x} ${y} ${x + 14} ${y}H${x + w - 14}Q${x + w} ${y} ${x + w} ${y + 14}V${y + 24}Z`, edge) + circle(x + 16, y + 12, 4.4, "#ff6f61") + circle(x + 30, y + 12, 4.4, "#ffc84a") + circle(x + 44, y + 12, 4.4, "#58d68d") + rect(x, y, w, h, "none", 14, `stroke="${edge}" stroke-width="4"`);
}

/** A command types itself, Clawd whacks the big Enter key, the output scrolls by. Twice. */
function terminal(t: number): string {
  let out = stage(t, { inner: "#3a5a45", outer: "#101d17", ray: 0.04, floor: "#22382c" });
  const st = Math.floor(t * 2);
  const c = t * 2 - st;
  const HIT = 0.58;
  const scroll = 2 * track(c, [[0, 0], [HIT + 0.04, 0], [0.84, 1]]);
  out += screen(26, 18, 204, 128, "#4d7a5f");
  let rows = "";
  for (let r = 0; r < 5; r++) {
    // rows alternate command / output; row 2 is the one being typed
    const nth = (((st + Math.floor(r / 2) + 1) % 2) + 2) % 2;
    const y = 52 + (r - 1 - scroll) * 25;
    if (y < 25) continue;
    if (r % 2 === 0) {
      const w = r < 2 ? 1 : r === 2 ? Math.ceil(clamp((c - 0.06) / 0.34) * 7) / 7 : 0;
      const len = [96, 122][nth]! * w;
      if (r < 4 || c > HIT) rows += stroke(`M44 ${n(y)}L52 ${n(y + 7)}L44 ${n(y + 14)}`, "#6ff0a4", 5);
      if (len > 1) rows += rect(64, y + 2, len, 10, "#eafff1", 5);
      if (r === 2 ? c < HIT + 0.02 : r === 4 && c >= HIT + 0.02) rows += rect(len ? 70 + len : 64, y - 1, 10, 16, "#6ff0a4", 2);
    } else {
      const w = r < 3 ? 1 : fling(clamp((c - HIT - 0.04) / 0.2));
      if (w > 0) rows += rect(44, y + 2, [146, 110][nth]! * w, 10, "#4f8064", 5);
    }
  }
  out += `<clipPath id="tw"><rect x="30" y="44" width="196" height="98"/></clipPath><g clip-path="url(#tw)">${rows}</g>`;
  // the key
  const down = kick(c, HIT, 0.22, 0.03);
  const KX = 208;
  out += shadow(KX, F + 4, 40) + rect(KX - 33, F - 18, 66, 22, "#2c4a3a", 7);
  out += g({ x: KX, y: F - 6 + 11 * down }, rect(-28, -34, 56, 34, mix("#58d68d", "#d6ffe4", 0.7 * down), 8) + rect(-28, -8, 56, 8, "#2f9d5f", 4) + stroke("M12 -27V-19H-10M-3 -26L-11 -19L-3 -12", "#0e3a22", 5.5));
  // the second whack is a bigger one
  const m: Motion = (u) => {
    const d = wrap(u) * 2;
    const big = d >= 1 ? 1 : 0.55;
    const e = d % 1;
    return {
      x: 104, y: F + 3 - big * 13 * arc((e - 0.42) / (HIT - 0.42)), s: 0.92,
      lean: keys(e, [[0.02, 0], [0.3, 0], [0.44, -6 * big], [HIT, 7, drop], [0.74, -2], [0.86, 0]]),
      lift: keys(e, [[0.02, 0], [0.32, 0], [0.42, -7 * big], [0.5, 5], [HIT, -9, drop], [0.72, 3], [0.86, 0]]),
      q: 1 - 0.1 * big * kick(e, HIT, 0.2, 0.05),
    };
  };
  const a = m(t);
  out += shadow(104, F + 5, 60, F + 3 - a.y, a.q);
  return out + perform(m, t, {
    eyes: c > HIT && c < 0.92 && st === 1 ? "happy" : "open",
    lookX: keys(c, [[0.04, -0.6], [0.32, 0.7], [0.42, 1], [HIT, 1], [0.7, 0.2], [0.9, -0.2]]),
    lookY: keys(c, [[0.04, -1], [0.32, -1], [0.42, 0.5], [HIT, 0.7], [0.7, -1]]),
    blink: blinks(t, 0.19, 0.38, 0.86),
    armL: 78 + 44 * kick(c, HIT, 0.3, 0.06),
    armR: keys(c, [[0.02, 84], [0.28, 84], [0.42, 146], [0.47, 148], [HIT, 66, drop], [0.66, 72], [0.86, 84]]),
  });
}

/** Tosses a sample into the flask, leans in, gets startled by the pop: test passed. */
function testing(t: number): string {
  let out = stage(t, { inner: "#7fb65a", outer: "#24451f", ray: 0.06, floor: "#416f33" });
  const THROW = 0.24;
  const LAND = 0.4;
  const POP = 0.62;
  const fizz = during(t, LAND, 0.86, 0.07);
  const slosh = 5 * wobble(t, LAND, 0.24, 2) + 7 * wobble(t, POP, 0.3, 3) + 1.5 * wave(t, 2);
  const FX = 190;
  const neck = F - 82;
  const wine = mix("#b07cf2", "#ff8ad8", fizz);
  let b = path("M-13 -96H13V-62L40 -14Q46 2 30 2H-30Q-46 2 -40 -14L-13 -62Z", "#ffffff", `opacity="0.3"`);
  b += path(`M-26 ${n(-38 + slosh)}Q-10 ${n(-42 - slosh)} 0 -38T26 ${n(-38 - slosh)}L38 -13Q43 -1 30 -1H-30Q-43 -1 -38 -13Z`, wine);
  for (let i = 0; i < 6; i++) {
    const k = wrap(t * 2 + i / 6);
    const r = (2.5 + (i % 3) * 1.4) * (0.45 + 0.9 * fizz) * Math.sin(Math.PI * k) ** 0.5;
    b += circle(-18 + i * 7 + 3 * Math.sin(k * TAU), -6 - k * 34, r, "#f3deff", `opacity="0.85"`);
  }
  b += stroke("M-13 -96V-62L-40 -14Q-46 2 -30 2H30Q46 2 40 -14L13 -62V-96", "#f6fff0", 5) + line(-19, -98, 19, -98, "#f6fff0", 8);
  const jolt = 0.12 * wobble(t, LAND, 0.14, 1) - 0.16 * wobble(t, POP - 0.05, 0.2, 1.5);
  out += shadow(FX, F + 4, 44);
  // the bubble that becomes the "passed" badge
  const grow = track(t, [[0, 0], [0.5, 0], [POP - 0.03, 0.45], [POP + 0.05, 1, back], [0.88, 1], [0.95, 0]]);
  const rise = track(t, [[0, 0], [0.52, 0], [POP, 1], [0.95, 1]]);
  const m: Motion = (u) => {
    const h = hop(u, POP - 0.01, 0.24, 20, 0.12);
    return {
      x: 82, y: F - h.h, s: 0.98,
      q: h.q * keys(u, [[0.02, 1], [0.14, 0.94], [THROW, 1.05], [0.32, 1], [0.95, 1]]),
      lean: keys(u, [[0.02, 0], [0.15, -9], [THROW, 7, drop], [0.34, 0], [0.42, 1], [0.54, 9], [POP - 0.02, 9.5], [POP + 0.05, -7, fling], [0.78, -2], [0.92, 0]]),
    };
  };
  const a = m(t);
  const pose: Pose = {
    squash: a.q, lean: a.lean,
    eyes: t > POP + 0.12 && t < 0.93 ? "happy" : t > LAND && t < POP + 0.12 ? "wide" : "open",
    lookX: keys(t, [[0.02, 0.5], [0.15, 0.2], [THROW, 1], [0.6, 1], [0.7, 0.8], [0.92, 0.5]]),
    lookY: keys(t, [[0.02, 0], [0.12, 0.4], [0.3, -1], [LAND, 0], [POP - 0.02, 0.1], [0.7, -1], [0.88, -0.6]]),
    blink: blinks(t, 0.07, 0.47, 0.95),
    armL: keys(t, [[0.02, 72], [0.15, 110], [THROW, 60], [0.4, 72], [POP, 72], [0.7, 146], [0.86, 146], [0.95, 72]]),
    armR: keys(t, [[0.02, 78], [0.15, 22], [THROW, 150, drop], [0.34, 96], [0.45, 74], [POP, 74], [0.7, 146], [0.86, 146], [0.95, 78]]),
  };
  out += shadow(82, F + 3, 58, F - a.y, a.q);
  out += perform(m, t, pose);
  const hand = handAt(a, pose, 1);
  const sample = (x: number, y: number, s: number, rot: number) => g({ x, y, sx: s, rot }, rect(-9, -9, 18, 18, "#ffd257", 5) + rect(-9, -9, 18, 7, "#ffe9a3", 4));
  if (t < THROW || t > 0.94) out += sample(hand.x + 4, hand.y - 11, t > 0.94 ? back((t - 0.94) / 0.06) : 1, a.lean ?? 0) + paw(hand.x, hand.y, 0.98, 0);
  const f = span(t, THROW, LAND - THROW);
  if (f >= 0) out += sample(lerp(152, FX, f), lerp(118, neck + 18, f) - 62 * arc(f), 1, f * 400);
  out += g({ x: FX, y: F + 2, rot: 3 * wobble(t, LAND, 0.3, 2), sx: 0.86 * (1 - jolt), sy: 0.86 * (1 + jolt) }, b);
  if (grow > 0.02) {
    const passed = t > POP;
    out += g({ x: FX - 6 * rise + 3 * wave(t, 2) * rise, y: neck - 8 - 66 * rise, sx: grow }, circle(0, 0, 33, passed ? "#f6fff0" : wine) + (passed ? stroke("M-15 1L-4 12L16 -11", "#3f9a4e", 10) : circle(-10, -10, 8, "#ffffff", `opacity="0.7"`)));
    const k = span(t, POP, 0.14);
    if (k >= 0) for (let i = 0; i < 6; i++) out += circle(FX - 6 + Math.cos(i * 1.05) * (34 + 24 * fling(k)), neck - 74 + Math.sin(i * 1.05) * (34 + 24 * fling(k)), 5 * (1 - k), "#ffc2ea");
  }
  return out;
}

const BLOCKS = ["#ffc84a", "#5cc99a", "#ff8a65", "#a78bf0"];

/** A crane lowers blocks; Clawd waves them down, hops at the thud and pushes the crooked one straight. */
function building(t: number): string {
  let out = stage(t, { inner: "#5fb0cf", outer: "#153f59", ray: 0.06 });
  const st = Math.floor(t * 3);
  const c = t * 3 - st;
  const LAND = 0.46;
  const BX = 192;
  const crooked = (i: number) => i % 3 === 2;
  const slide = 40 * track(c, [[0, 0], [0.76, 0], [0.97, 1]]);
  const high = c < LAND ? keys(c, [[0, 150], [0.3, 16], [0.36, 16], [LAND, 0, drop]]) : 0;
  const sway = c < 0.36 ? 7 * Math.sin(c * 14) * (1 - c / 0.36) : 0;
  const askew = crooked(st) ? 1 - track(c, [[0, 0], [0.6, 0], [0.7, 1, back]]) : 0;
  const block = (y: number, color: string, x = BX, rot = 0) => g({ x, y, rot }, rect(-37, -40, 74, 40, color, 6) + rect(-37, -40, 74, 9, "#ffffff", 5, `opacity="0.35"`) + circle(-17, -17, 5, "#000000", `opacity="0.13"`) + circle(17, -17, 5, "#000000", `opacity="0.13"`));
  const thud = kick(c, LAND, 0.2, 0.01);
  let tower = "";
  for (let i = 0; i < 4; i++) {
    const last = i === 3;
    tower += block(38 - i * 40 + slide - (last ? high : 0), BLOCKS[(st + i) % 3]!, last ? 9 * askew + sway : 0, last ? 5 * askew + sway * 0.6 : 0);
  }
  // hook and cable: let go at the thud, then up and away
  const hookY = c < LAND ? F - 122 - high : F - 122 - 170 * track(c, [[0, 0], [LAND, 0], [0.8, 1, drop]]);
  if (hookY > -20) out += line(BX + 2, -10, BX + (c < LAND ? sway : 0), hookY - 10, "#ffd257", 4) + g({ x: BX + (c < LAND ? sway : 0), y: hookY }, rect(-10, -16, 20, 12, "#f0b429", 3) + stroke("M0 -4V2Q9 6 4 12Q-3 16 -8 9", "#e9eef3", 4.5));
  out += g({ x: BX, y: F, sx: 1 + 0.035 * thud, sy: 1 - 0.05 * thud }, tower);
  out += ellipse(128, F + 66, 210, 66, tint({ inner: "#2f7391", outer: "#2f7391", floor: "#2f7391" }).floor!);
  for (const side of [-1, 1]) {
    const k = span(c, LAND, 0.26);
    if (k >= 0) out += circle(BX + side * (40 + 18 * fling(k)), F - 80 - 8 * k, 7 * (1 - k), "#ffffff", `opacity="0.7"`);
  }
  const m: Motion = (u) => {
    const d = wrap(u) * 3;
    const e = d % 1;
    const push = crooked(Math.floor(d));
    return {
      x: 82 + (push ? keys(e, [[0.5, 0], [0.56, -5], [0.68, 11, drop], [0.8, 9], [0.95, 0]]) : 0), y: F - (push ? 5 : 12) * arc((e - LAND) / 0.14), s: 0.98,
      lean: keys(e, push ? [[0.02, 0], [0.3, 2], [0.45, 0], [0.56, -7], [0.68, 8, drop], [0.78, 5], [0.95, 0]] : [[0.02, 0], [0.3, 3], [LAND, 1], [0.55, -4], [0.72, 0]]),
      lift: keys(e, [[0, 0], [0.12, 3], [0.4, -6], [LAND, -6], [0.52, 4], [0.66, -4], [0.76, 0]]),
    };
  };
  const push = crooked(st);
  const a = m(t);
  out += shadow(a.x, F + 3, 58, F - a.y);
  return out + perform(m, t, {
    eyes: push && c > 0.56 && c < 0.7 ? "strain" : c > 0.7 && c < 0.95 ? "happy" : c > LAND && c < 0.6 ? "wide" : "open",
    lookX: 1, lookY: keys(c, [[0, -1], [0.2, -0.8], [LAND, 0.1], [0.7, 0], [0.9, -1]]),
    blink: blinks(t, 0.1, 0.42, 0.7),
    armL: keys(c, [[0, 66], [0.4, 66], [0.52, 120], [0.7, 66]]) + (push ? 0 : 70 * during(c, 0.66, 0.96, 0.1)),
    armR: keys(c, push ? [[0, 104], [0.4, 90], [0.56, 60], [0.68, 100, drop], [0.8, 96], [0.95, 104]] : [[0, 104], [0.05, 140], [0.14, 100], [0.23, 140], [0.32, 96], [LAND, 78], [0.54, 132], [0.7, 140], [0.86, 140]]),
    hat: "cap",
  });
}

/** Parcels thump into the box; Clawd follows each one, ducks inside and pops out cheering. */
function installing(t: number): string {
  let out = stage(t, { inner: "#7484dc", outer: "#1e2660", ray: 0.05, floor: "#343f8c" });
  const drops: Array<[number, number, number]> = [[0.15, 62, 0], [0.33, 194, 1], [0.51, 62, 2]];
  const UP = 0.76;
  const thump = drops.reduce((s, [at]) => s + kick(t, at, 0.12, 0.012), 0);
  const flap = drops.reduce((s, [at]) => s + wobble(t, at, 0.2, 1.5), 0) + 1.6 * wobble(t, UP - 0.02, 0.24, 1.5);
  const m: Motion = (u) => ({
    x: 128, y: F - 38 + keys(u, [[0, 0], [0.15, 0], [0.18, 7, fling], [0.25, 0], [0.33, 0], [0.36, 7, fling], [0.43, 0], [0.51, 0], [0.54, 8, fling], [0.59, 3], [0.67, 37], [0.72, 38], [UP + 0.04, -20, back], [0.88, -4], [0.95, 0]]), s: 1.06,
    q: keys(u, [[0, 1], [0.15, 1], [0.18, 0.93, fling], [0.25, 1.02], [0.33, 1], [0.36, 0.93, fling], [0.43, 1.02], [0.51, 1], [0.54, 0.92, fling], [0.59, 1], [0.67, 0.8], [0.72, 0.8], [UP, 1.15], [0.84, 0.95], [0.9, 1.02], [0.96, 1]]),
    rot: keys(u, [[0, 0], [0.12, -4], [0.17, 2], [0.3, 4], [0.35, -2], [0.48, -4], [0.54, 1], [0.62, 0], [UP, 0], [0.82, -5], [0.88, 5], [0.95, 0]]),
  });
  const out2 = perform(m, t, {
    eyes: t > UP && t < 0.96 ? "happy" : t > 0.58 && t < UP ? "focus" : "open",
    lookX: keys(t, [[0, 0], [0.05, -1], [0.17, -1], [0.23, 1], [0.35, 1], [0.41, -1], [0.53, -1], [0.6, 0], [0.96, 0]]),
    lookY: keys(t, [[0, -0.6], [0.05, -1.2], [0.16, 0.9, drop], [0.22, -1.2], [0.34, 0.9, drop], [0.4, -1.2], [0.52, 0.9, drop], [0.62, 0], [0.9, -0.4]]),
    blink: blinks(t, 0.2, 0.57, 0.97),
    armL: keys(t, [[0, 112], [0.57, 112], [0.64, -10], [0.72, -10], [UP + 0.02, 156], [0.82, 126], [0.87, 156], [0.92, 126], [0.98, 112]]),
    armR: keys(t, [[0, 112], [0.57, 112], [0.64, -10], [0.72, -10], [UP + 0.02, 156], [0.82, 126], [0.87, 156], [0.92, 126], [0.98, 112]]),
    legs: t > UP - 0.02,
  });
  const LEN = 0.19;
  let falling = "";
  drops.forEach(([at, x, color], i) => {
    const k = span(t, at - LEN, LEN + 0.03);
    if (k >= 0) falling += g({ x, y: -24 + 206 * drop(k), rot: (i % 2 ? -1 : 1) * 150 * k }, rect(-19, -19, 38, 38, BLOCKS[color]!, 7) + rect(-4, -19, 8, 38, "#ffffff", 0, `opacity="0.55"`));
  });
  const s = span(t, UP, 0.22);
  if (s >= 0) [[40, 92], [62, 40], [196, 38], [220, 92]].forEach(([x, y], i) => (out += twinkle(x!, y!, 15 * Math.sin(Math.PI * s), i % 2 ? "#ffd98a" : "#ffffff")));
  const rumble = during(t, 0.62, UP - 0.02, 0.02) * wave(t, 18);
  out += shadow(128, F + 5, 92, 0, 1 - 0.05 * thump) + out2 + falling;
  return out + g({ x: 128 + 2.5 * rumble, y: F + 4, rot: 0.8 * rumble, sx: 1 + 0.03 * thump, sy: 1 - 0.06 * thump }, g({ x: -88, y: -62, rot: 16 * flap }, path("M0 0L-20 -22L22 -28L34 0Z", "#e0b07a")) + g({ x: 88, y: -62, rot: -16 * flap }, path("M0 0L20 -22L-22 -28L-34 0Z", "#e0b07a")) + rect(-88, -64, 176, 64, "#c98f57", 6) + rect(-88, -64, 176, 10, "#a87341", 4) + rect(-12, -64, 24, 64, "#e8c79a", 0, `opacity="0.55"`) + spark(50, -26, 34, 0, "#7d5230"));
}

/** Holds the magnifier to one eye, scans a page line by line, then swaps to the other eye and page. */
function reading(t: number): string {
  let out = stage(t, { inner: "#d99a4a", outer: "#5c3110", ray: 0.06, floor: "#8a5320" });
  const lens = (u: number) => keys(u, [[0.01, -1], [0.38, -1], [0.42, -1.12], [0.5, 1.1], [0.55, 1], [0.88, 1], [0.92, 1.12], [0.985, -1.06]]);
  const pages: Array<[number, number, number, number]> = [[50, 80, -13, 0.03], [206, 78, 12, 0.55], [128, 54, 0, -1]];
  for (const [x, y, r, at] of pages) {
    const mine = at < 0 ? 0 : during(t, at - 0.03, at + 0.33, 0.06);
    const done = at < 0 ? -1 : clamp((t - at) / 0.3) * 5;
    const hot = at < 0 ? -1 : t >= at && t < at + 0.31 ? Math.min(4, Math.floor(done)) : -1;
    let b = rect(-36, -46, 72, 92, "#fff8ea", 8) + path("M16 -46H28Q36 -46 36 -38V-26Z", "#eed8b4");
    for (let i = 0; i < 5; i++) b += rect(-25, -27 + i * 14, i === 4 ? 26 : i === 0 ? 34 : 50, i === hot ? 9 : 7, i === hot ? "#e0502e" : i === 0 ? "#eba182" : "#dcc6a4", 3.5);
    out += g({ x: x - 3 * Math.sign(r) * mine, y: y - 7 * mine, rot: r * (1 - 0.35 * mine) + 2 * wobble(t, at < 0 ? 0.5 : at + 0.31, 0.3, 1.5), sx: 1 + 0.09 * mine }, b);
  }
  const p = lens(t);
  const m: Motion = (u) => ({ x: 128 + 3 * lens(u), y: F, s: 1.12, lean: 3.5 * lens(u - 0.03), lift: keys(u, [[0.02, 2], [0.36, 2], [0.45, -5], [0.55, 2], [0.86, 2], [0.94, -5]]) });
  out += shadow(128 + 3 * p, F + 3, 68);
  // three quick reading jumps per page
  const scan = keys(t, [[0.03, -1], [0.1, -1], [0.12, 0.4], [0.18, 0.4], [0.2, -0.8], [0.26, -0.8], [0.28, 0.5], [0.36, 0.5], [0.5, 0], [0.58, -0.4], [0.62, -0.4], [0.64, 1], [0.7, 1], [0.72, -0.3], [0.78, -0.3], [0.8, 1], [0.87, 1]]);
  const shut = blinks(t, 0.23, 0.45, 0.75, 0.95);
  out += perform(m, t, { lookX: 0.35 * p + 0.35 * scan, lookY: -0.5, blink: shut, armL: 66 + 12 * p, armR: 8 + 24 * p });
  const mx = 128 + 34 * p;
  const my = 150 - 10 * (1 - Math.min(1, p * p));
  out += g({ x: mx, y: my, rot: 5 * p }, line(23, 23, 52, 52, "#4b2a16", 14) + line(34, 34, 51, 51, "#7b4a28", 7) + paw(46, 47, 1.12, -42));
  // the lens shows the nearest eye much bigger
  const near = p < 0 ? -1 : 1;
  const ex = (128 + 3 * p + near * 30 - mx) * 1.7 + 6 * scan;
  const eh = 52 * (1 - 0.86 * shut);
  out += `<clipPath id="lens"><circle cx="${n(mx)}" cy="${n(my)}" r="32"/></clipPath>` + circle(mx, my, 32, "#eba68b");
  out += `<g clip-path="url(#lens)">${rect(mx + ex - 15, my - eh / 2 - 1, 30, eh, "#241512", 6)}${eh > 24 ? rect(mx + ex - 9, my - eh / 2 + 6, 11, 11, "#ffffff", 3) : ""}</g>`;
  return out + circle(mx, my, 33, "none", `stroke="#fff3dc" stroke-width="8"`) + stroke(`M${n(mx - 21)} ${n(my - 9)}Q${n(mx - 16)} ${n(my - 21)} ${n(mx - 4)} ${n(my - 23)}`, "#ffffff", 4.5);
}

/** Walks the globe round, spots a paper plane coming, ducks, and hops with delight as it flies on. */
function web(t: number): string {
  let out = stage(t, { inner: "#3f7fd6", outer: "#10264f", ray: 0.05 });
  for (const [x, y, r, p] of [[36, 48, 7, 0], [218, 40, 6, 0.4], [230, 112, 4, 0.7], [22, 120, 4, 0.2]] as const) out += twinkle(x, y, r * (0.5 + 0.5 * wave01(t, 1, p)));
  const cx = 128;
  const R = 94;
  const G = 160;
  const m: Motion = (u) => {
    const h = hop(u, 0.62, 0.22, 26, 0.12);
    const go = 1 - during(u, 0.36, 0.86, 0.05);
    return {
      x: 128, y: G + 3 * kick(u, 0.79, 0.12) - h.h - 3.5 * go * Math.abs(wave(u, 3)), s: 0.98, rot: 2.5 * go * wave(u, 3),
      q: h.q * keys(u, [[0.3, 1], [0.35, 1.05], [0.41, 0.7, fling], [0.56, 0.72], [0.62, 1], [0.95, 1]]),
      lean: keys(u, [[0.02, 3], [0.28, 3], [0.35, -5], [0.42, 0], [0.56, 0], [0.7, -4], [0.9, 3]]),
    };
  };
  const a = m(t);
  const dip = 4 * kick(t, 0.79, 0.14);
  const cy = 250 + dip;
  out += circle(cx, cy, R + 9, "#9fd0ff", `opacity="0.25"`) + circle(cx, cy, R, "#5db7ff");
  out += `<clipPath id="gl"><circle cx="${cx}" cy="${n(cy)}" r="${R}"/></clipPath><g clip-path="url(#gl)"><g transform="rotate(${n(-t * 120)} ${cx} ${n(cy)}) translate(0 ${n(cy)})">`;
  for (let i = 0; i < 3; i++)
    out += `<g transform="rotate(${i * 120} ${cx} 0)">` + path(`M${cx - 40} -88Q${cx - 14} -104 ${cx + 6} -84Q${cx + 20} -66 ${cx - 4} -58Q${cx - 16} -40 ${cx - 32} -56Q${cx - 52} -68 ${cx - 40} -88Z`, "#7fe0a2") + path(`M${cx + 44} -76Q${cx + 62} -74 ${cx + 60} -54Q${cx + 46} -40 ${cx + 38} -56Z`, "#7fe0a2") + "</g>";
  out += `</g>${shadow(cx, cy - R + 5, 58, G - a.y, a.q)}</g>` + circle(cx, cy, R - 2, "none", `stroke="#d6ecff" stroke-width="4" opacity="0.7"`);
  // paper plane, right to left, just over the ducked head
  const k = span(t, 0.36, 0.3);
  if (k >= 0) {
    const px = 292 - 330 * k;
    const py = 52 + 26 * Math.sin(k * Math.PI);
    for (let i = 0; i < 3; i++) out += line(px + 30 + i * 6, py - 8 + i * 8, px + 58 - i * 5, py - 10 + i * 8, "#d6ecff", 3, `opacity="0.7"`);
    out += g({ x: px, y: py, sx: -1.75, sy: 1.75, rot: -16 * Math.cos(k * Math.PI) }, path("M-16 -10L20 0L-16 12L-9 1Z", "#ffffff") + path("M-9 1L20 0L-10 6Z", "#b9d0ee"));
  }
  const swing = 24 * (1 - during(t, 0.3, 0.86, 0.05)) * wave(t, 3);
  const cheer = during(t, 0.64, 0.84, 0.05);
  const low = during(t, 0.36, 0.6, 0.05);
  const air = hop(t, 0.62, 0.22, 26).v;
  return out + perform(m, t, {
    eyes: t > 0.27 && t < 0.4 ? "wide" : t > 0.4 && t < 0.58 ? "strain" : t > 0.66 && t < 0.86 ? "happy" : "open",
    lookX: keys(t, [[0.02, 0.7], [0.2, 0.7], [0.28, 1.1], [0.42, 0.4], [0.58, -1.1], [0.84, -1], [0.95, 0.7]]),
    lookY: keys(t, [[0.02, 0], [0.24, -0.3], [0.3, -0.8], [0.42, 0.4], [0.58, -0.4], [0.7, -0.8], [0.9, 0]]),
    blink: blinks(t, 0.12, 0.61, 0.92),
    armL: 92 + swing + 66 * cheer - 34 * low, armR: 92 - swing + 66 * cheer - 34 * low,
    walk: t * 6, stride: 5 * (1 - during(t, 0.6, 0.86, 0.04)), dangle: air * 12, splay: 8 * Math.abs(air),
  });
}

/** The rocket sinks and gathers power, kicks upwards on a long flame, then coasts back down. */
function shipping(t: number): string {
  let out = stage(t, { inner: "#5d58c9", outer: "#191544" });
  const GO = 0.36;
  const thrust = (u: number) => keys(u, [[0.05, 0], [0.2, 0], [0.32, -0.6], [0.42, 1, fling], [0.62, 0.85], [0.85, 0]]);
  const th = thrust(t);
  // one lap of stars all the time and one more during the boost
  const travel = t + track(t, [[0, 0], [0.3, 0], [0.68, 1]]);
  for (let i = 0; i < 12; i++) {
    const k = wrap(travel + ((i * 37) % 100) / 100);
    const x = 14 + ((i * 71) % 230);
    const len = 14 + 44 * Math.max(0, th);
    out += line(x, -60 + k * 380, x, -60 + len + k * 380, "#cfcbff", 3.5, `opacity="${n(0.3 + (i % 3) * 0.2)}"`);
  }
  const shake = during(t, 0.22, 0.66, 0.06) * wave(t, 17);
  const y = 128 + keys(t, [[0.04, 0], [0.2, 0], [0.33, 13], [0.36, 13], [0.5, -13, back], [0.62, -12], [0.95, 0]]);
  const q = keys(t, [[0.04, 1], [0.2, 1], [0.33, 0.92], [0.36, 0.92], [0.42, 1.1, fling], [0.55, 1.03], [0.7, 1]]);
  const tilt = keys(t, [[0, 5], [0.24, 0], [0.6, 0], [0.78, -5]]);
  const lick = 0.1 * wave(t, 12) + 0.05 * wave(t, 7);
  const fl = 0.95 + 0.62 * th + lick;
  // puffs of smoke pushed out by the kick
  for (let i = 0; i < 6; i++) {
    const k = span(t, GO + 0.01 + i * 0.025, 0.34);
    if (k >= 0) out += circle(128 + (i % 2 ? -1 : 1) * (10 + 11 * i * fling(k) + 14 * k), 226 + 26 * k, 17 * Math.sin(Math.PI * (0.15 + 0.85 * k)), "#ffffff", `opacity="0.35"`);
  }
  let r = path(`M-24 72Q${n(-6 * lick * 8)} ${n(74 + 88 * fl)} 24 72Z`, "#ff9a3d") + path(`M-14 72Q0 ${n(74 + 54 * fl)} 14 72Z`, "#ffe07a");
  r += path("M-38 30L-66 74L-34 66Z", "#d95b45") + path("M38 30L66 74L34 66Z", "#d95b45");
  r += path("M0 -112Q46 -66 42 30L34 74H-34L-42 30Q-46 -66 0 -112Z", "#f7f3ff") + path("M0 -112Q46 -66 42 30L34 74H12Q30 -20 0 -112Z", "#d9d2f3") + path("M0 -112Q24 -88 34 -58H-34Q-24 -88 0 -112Z", "#e07b56");
  r += rect(-34, 60, 68, 14, "#8d84c9", 5);
  const cheer = during(t, 0.55, 0.92, 0.06);
  const pilot = clawd(
    { x: 0, y: 54 + keys(t, [[0.04, 0], [0.2, 0], [0.33, -4], [0.42, 9], [0.55, 4], [0.66, -3], [0.8, 0]]), s: 0.68, rot: -tilt * 0.8 },
    { eyes: t > 0.24 && t < 0.38 ? "wide" : t > 0.38 && t < 0.54 ? "strain" : t > 0.54 && t < 0.95 ? "happy" : "open", squash: keys(t, [[0.2, 1], [0.36, 1.04], [0.43, 0.84, fling], [0.6, 1.04], [0.7, 1]]), blink: blinks(t, 0.12, 0.2), lookY: keys(t, [[0.05, -0.2], [0.3, -1], [0.7, 0]]), armL: 80, armR: 80 + 76 * cheer + 16 * cheer * wave(t, 6), hatRot: 0, flop: 0 },
  );
  return out + g({ x: 128 + 2.2 * shake, y, rot: tilt, sx: 0.93 / q, sy: 0.93 * q }, r + `<clipPath id="pt"><circle cx="0" cy="2" r="35"/></clipPath>` + circle(0, 2, 41, "#e07b56") + circle(0, 2, 35, "#25305f") + `<g clip-path="url(#pt)">${pilot}</g>` + stroke("M-24 -14Q-18 -25 -6 -28", "#ffffff", 4.5, `opacity="0.7"`));
}

function gear(x: number, y: number, r: number, rot: number, color: string, hole: string): string {
  let teeth = "";
  for (let i = 0; i < 8; i++) teeth += `<g transform="rotate(${i * 45})">${rect(-r * 0.2, -r * 1.24, r * 0.4, r * 0.5, color, 3)}</g>`;
  return g({ x, y, rot }, teeth + circle(0, 0, r, color) + circle(0, 0, r * 0.42, hole));
}

/** Two heavy pulls on the wrench; the gears only move because of them. */
function tools(t: number): string {
  let out = stage(t, { inner: "#5f7d96", outer: "#1b2a38", ray: 0.05, floor: "#33495c" });
  const st = Math.floor(t * 2);
  const c = t * 2 - st;
  const turn = 22.5 * (st + track(c, [[0, 0], [0.34, 0], [0.56, 1.12, drop], [0.66, 1]]));
  const HX = 206;
  const HY = 74;
  const effort = during(c, 0.32, 0.56, 0.06);
  out += gear(62, 62, 36, -turn, "#ffd257", "#4a657c") + gear(134, 44, 25, turn + 22, "#dfe9f2", "#516d85") + gear(HX, HY, 34, 8 - turn, "#ff9d78", "#445e74");
  const m: Motion = (u) => {
    const e = wrap(u * 2);
    return {
      x: 118 + 1.2 * during(e, 0.32, 0.52, 0.06) * wave(e, 9), y: F, s: 1.02,
      lift: keys(e, [[0.04, 0], [0.22, 7], [0.32, 7], [0.55, -11, drop], [0.68, -3], [0.84, 0]]),
      lean: keys(e, [[0.04, 0], [0.22, 5], [0.32, 5], [0.55, -7, drop], [0.68, -2], [0.84, 0]]),
      q: keys(e, [[0.04, 1], [0.24, 1.03], [0.55, 0.93, drop], [0.7, 1.02], [0.84, 1]]),
    };
  };
  const a = m(t);
  const pose: Pose = {
    squash: a.q, lean: a.lean, lift: a.lift,
    eyes: effort > 0.3 ? "strain" : c > 0.58 && c < 0.9 && st === 1 ? "happy" : "open",
    lookX: 0.8, lookY: keys(c, [[0.04, -0.7], [0.3, -1], [0.6, -0.4], [0.75, -0.9]]), blink: blinks(t, 0.08, 0.36, 0.95),
    armL: keys(c, [[0.04, 66], [0.22, 104], [0.55, 40, drop], [0.8, 66]]),
    armR: keys(c, [[0.04, 128], [0.24, 158], [0.32, 158], [0.55, 104, drop], [0.68, 108], [0.92, 128]]),
    hat: "cap",
  };
  out += shadow(118, F + 3, 64, 0, a.q) + perform(m, t, pose);
  // the wrench always bites the hub and passes through the hand
  const hand = handAt(a, pose, 1);
  const rot = (Math.atan2(hand.y - HY, hand.x - HX) * 180) / Math.PI - 90;
  out += g({ x: HX, y: HY, rot }, rect(-6.5, 10, 13, 88, "#dfe9f2", 6.5) + path("M-20 -14Q-24 14 0 20Q24 14 20 -14L9 -6V6H-9V-6Z", "#f2f7fb", `stroke="#9db0c2" stroke-width="2.5"`)) + paw(hand.x, hand.y, 1.04, rot);
  const k = span(c, 0.54, 0.24);
  if (k >= 0) for (let i = 0; i < 5; i++) out += g({ x: HX + Math.cos(i * 1.26 - 1.4) * (30 + 26 * fling(k)), y: HY + Math.sin(i * 1.26 - 1.4) * (30 + 26 * fling(k)) }, path(sparklePath(10 * (1 - k)), "#fff2b8"));
  return out;
}

/** Politely gets your attention: waves, then looks up at the question, taps a foot and waits. */
function waiting(t: number): string {
  let out = stage(t, { inner: "#ffd873", outer: "#e59a22", ray: 0.22, floor: "#d28a1a" });
  const pop = 1 + 0.09 * wobble(t, 0.1, 0.3, 1.5) + 0.05 * wobble(t, 0.62, 0.24, 1);
  out += g({ x: 174, y: 60, sx: pop, rot: keys(t, [[0.04, 0], [0.18, 6], [0.34, 3], [0.6, 0], [0.72, -5], [0.9, 0]]) }, path("M-34 32L-46 62L-4 40Z", "#ffffff") + ellipse(0, 0, 58, 46, "#ffffff") + stroke("M-13 -13Q-12 -27 2 -27Q16 -26 15 -13Q14 -4 1 1V8", "#d8553a", 11) + circle(1, 25, 7, "#d8553a"));
  const m: Motion = (u) => ({
    x: 110, y: F, s: 1.04,
    lift: keys(u, [[0.02, 0], [0.07, -5], [0.14, 6], [0.44, 5], [0.54, 0]]),
    lean: keys(u, [[0.02, 0], [0.07, -2], [0.15, 4], [0.44, 4], [0.58, 0], [0.66, 5], [0.86, 5], [0.95, 0]]),
    q: 1 + 0.012 * wave(u, 2),
  });
  const up = keys(t, [[0.05, 0], [0.13, 1, back], [0.45, 1], [0.55, 0]]);
  const tap = during(t, 0.64, 0.88, 0.03) * Math.max(0, wave(t, 13));
  out += shadow(110, F + 3, 64);
  return out + perform(m, t, {
    eyes: t > 0.12 && t < 0.46 ? "wide" : "open",
    lookX: keys(t, [[0.02, 0], [0.55, 0], [0.63, 0.9], [0.86, 0.9], [0.95, 0]]), lookY: keys(t, [[0.02, 0], [0.55, 0], [0.63, -1.1], [0.86, -1.1], [0.95, 0]]),
    blink: blinks(t, 0.04, 0.28, 0.59, 0.91),
    armL: 58 + 76 * up + 22 * during(t, 0.13, 0.46, 0.04) * wave(t, 9), armR: 60 + 10 * up, feet: [0, 0, 0, 8 * tap],
  });
}

const CONF = ["#ff6f61", "#ffd257", "#5cc99a", "#6aa9f0", "#c08bff", "#ffffff"];

const scrap = (i: number, x: number, y: number, rot: number, s = 1) => g({ x, y, rot, sx: s }, i % 4 === 0 ? circle(0, 0, 5.5, CONF[i % 6]!) : rect(-7.5, -4.5, 15, 9, CONF[i % 6]!, 2));

/** Two poppers in the lower corners. The pieces fly up, hang, and tumble out of the picture. */
function poppers(t: number, at: number, len: number, count = 24): string {
  let o = "";
  for (let i = 0; i < count; i++) {
    const side = i % 2 ? 1 : -1;
    const k = span(t, at + (i % 5) * 0.012, len);
    if (k < 0) continue;
    const e = 1 - (1 - k) ** 2.4;
    const reach = 20 + ((i * 47) % 112);
    const high = 150 + ((i * 31) % 80);
    o += scrap(i, 128 + side * (150 - reach * e) + 7 * Math.sin(k * 9 + i), 226 - high * 1.25 * e + 330 * k ** 2.6, i * 40 + k * 560, Math.min(1, k * 12));
  }
  return o;
}

/** A small hop to load up, then the big leap with arms thrown high; confetti goes off at the top. */
function done(t: number): string {
  let out = stage(t, { inner: "#ffb59a", outer: "#d1553c", ray: 0.16, spin: true, floor: "#b94a34" });
  const small = (u: number) => hop(u, 0.02, 0.32, 15, 0.12);
  const big = (u: number) => hop(u, 0.34, 0.6, 46, 0.2);
  const m: Motion = (u) => ({ x: 128, y: F - small(u).h - big(u).h, s: 1.1, q: small(u).q * big(u).q, rot: keys(u, [[0.02, 0], [0.16, -4], [0.34, 0], [0.48, 0], [0.58, 9], [0.7, -7], [0.8, 0], [0.95, 0]]) });
  const a = m(t);
  const b = big(t);
  for (let i = 0; i < 9; i++) {
    const k = wrap(t + ((i * 61) % 100) / 100);
    out += scrap(i, 14 + ((i * 101) % 232) + 8 * Math.sin((k * 2 + i) * Math.PI), -14 + k * 284, k * 720 + i * 40);
  }
  out += poppers(t, 0.5, 0.8, 26);
  out += shadow(128, F + 3, 72, F - a.y, a.q);
  const up = keys(t, [[0.02, 118], [0.09, 84], [0.18, 138], [0.32, 110], [0.45, 40], [0.54, 152, fling], [0.76, 146], [0.84, 92], [0.95, 118]]);
  return out + perform(m, t, { eyes: t > 0.38 && t < 0.49 ? "strain" : "happy", armL: up + 14 * during(t, 0.52, 0.76) * wave(t, 6), armR: up - 14 * during(t, 0.52, 0.76) * wave(t, 6), hat: "party", dangle: 10 * b.v, splay: 14 * during(t, 0.5, 0.77, 0.06) });
}

/** Sighs under a private rain cloud, peeks up at the wrong moment, gets zapped and slumps again. */
function error(t: number): string {
  let out = stage(t, { inner: "#75839a", outer: "#262f3f", floor: "#445063" });
  const ZAP = 0.46;
  const hit = kick(t, ZAP, 0.2, 0.015);
  for (let i = 0; i < 9; i++) {
    const k = wrap(t * 3 + ((i * 37) % 100) / 100);
    const x = 54 + i * 18.5;
    if (k < 0.93) out += line(x - k * 8, 62 + k * 150, x - k * 8 - 3, 76 + k * 150, "#a9d8ff", 4.5, `opacity="${n(0.9 - k * 0.5)}"`);
  }
  out += ellipse(128, F + 4, 92, 10, "#8fc4ee", `opacity="0.35"`);
  for (let i = 0; i < 2; i++) {
    const k = wrap(t * 3 + i / 2);
    out += ellipse(i ? 54 : 204, F + 5, 4 + 16 * k, 1 + 4 * k, "none", `stroke="#cfe8ff" stroke-width="2.5" opacity="${n(0.8 * (1 - k) * Math.min(1, k * 8))}"`);
  }
  const m: Motion = (u) => {
    const h = 17 * arc((wrap(u) - ZAP - 0.02) / 0.14);
    const shiver = during(u, ZAP + 0.12, 0.82, 0.05);
    return {
      x: 128 + 3 * shiver * wave(u, 14), y: F - h, s: 1.04,
      q: keys(u, [[0.02, 0.92], [0.12, 0.98], [0.26, 0.88], [0.34, 0.92], [ZAP - 0.02, 1], [ZAP + 0.05, 1.12, fling], [0.6, 0.82], [0.68, 0.98], [0.82, 0.97], [0.95, 0.92]]),
      lean: keys(u, [[0.02, -3], [0.26, -4], [0.38, 1], [ZAP, 1], [0.6, 3], [0.82, 1], [0.95, -3]]),
      lift: keys(u, [[0.02, -5], [0.12, -1], [0.26, -8], [0.4, 2], [0.56, 2], [0.62, -4], [0.82, -2], [0.95, -5]]),
    };
  };
  const a = m(t);
  out += shadow(128, F + 3, 68, F - a.y, a.q);
  const arms = keys(t, [[0.02, 28], [0.38, 34], [ZAP, 40], [ZAP + 0.05, 146, fling], [0.58, 132], [0.68, 48], [0.95, 28]]);
  out += perform(m, t, { eyes: t > ZAP - 0.01 && t < 0.64 ? "strain" : "sad", lookX: keys(t, [[0.02, -0.3], [0.3, -0.3], [0.38, 0.2], [0.64, 0], [0.76, 0.4], [0.9, -0.3]]), lookY: keys(t, [[0.02, 0.8], [0.3, 0.9], [0.38, -0.7], [ZAP, -0.7], [0.66, 0.6], [0.9, 0.8]]), blink: blinks(t, 0.16, 0.33, 0.74, 0.78), armL: arms, armR: arms });
  const bolt = span(t, ZAP - 0.03, 0.12);
  if (bolt >= 0) out += g({ x: 134, y: 78, sx: 0.72, sy: 0.72 * Math.min(1, bolt * 5) }, path("M-2 0L-24 38H-7L-20 72L20 26H1L14 0Z", "#ffe27a", `stroke="#fff6cf" stroke-width="3" opacity="${n(clamp(3 * (1 - bolt)))}"`));
  const cx = 128 + keys(t, [[0.1, -5], [0.4, 4], [0.7, 4]]);
  return out + g({ x: cx, y: 86 - 4 * hit, sx: 1 + 0.07 * hit, sy: 1 - 0.09 * hit }, circle(-44, -26, 27, "#c6cfdd") + circle(-10, -42, 36, "#dce3ee") + circle(34, -32, 30, "#c6cfdd") + rect(-70, -28, 134, 28, "#c6cfdd", 14));
}

/** Heaves the trophy up, it flips in the air, lands on the head and gets shown off. */
function record(t: number): string {
  let out = stage(t, { inner: "#4e6fe0", outer: "#141d56", ray: 0.09, spin: true, floor: "#2b3f9c" }, 214, false);
  const UP = 0.2;
  const CATCH = 0.5;
  for (let i = 0; i < 14; i++) {
    const k = wrap(t + ((i * 61) % 100) / 100);
    out += g({ x: 8 + ((i * 47) % 240) + 6 * wave(k, 1), y: -14 + k * 284, rot: k * 720 + i * 40 }, rect(-6.5, -4, 13, 8, i % 3 ? "#ffd257" : "#ffffff", 2));
  }
  const m: Motion = (u) => {
    const brag = during(u, 0.62, 0.94, 0.05);
    return {
      x: 128, y: F - 10 * arc((wrap(u) - UP) / 0.16), s: 0.96,
      q: keys(u, [[0.02, 1], [0.13, 0.8], [0.16, 0.8], [UP + 0.02, 1.12], [0.34, 1], [CATCH - 0.03, 1.05], [CATCH + 0.03, 0.82, fling], [0.6, 1.04], [0.66, 1], [0.95, 1]]),
      lean: 3.5 * brag * wave(u, 3),
    };
  };
  const a = m(t);
  const f = clamp((t - UP) / (CATCH - UP));
  const air = f > 0 && f < 1;
  const jolt = 0.12 * wobble(t, CATCH, 0.16, 1);
  const rim = headY(a) + 1;
  // -38 is the middle of the cup, so the flip turns around it
  const cupY = (air ? lerp(F - TOP, F - TOP * 0.97, f) - 42 * arc(f) : rim) - 22.5;
  const cup = stroke("M-31 -44Q-56 -44 -50 -22Q-44 -6 -22 -8M31 -44Q56 -44 50 -22Q44 -6 22 -8", "#f0a92e", 8) + path("M-34 -54H34Q34 -4 0 4Q-34 -4 -34 -54Z", "#ffc93c") + path("M-34 -54H-14Q-14 -14 0 4Q-34 -4 -34 -54Z", "#ffe08a", `opacity="0.75"`) + rect(-7, 0, 14, 16, "#f0a92e") + rect(-25, 14, 50, 11, "#d98d1c", 4) + spark(3, -30, 34, 0, "#ffffff");
  // glint sweeping over the cup
  const gl = span(t, 0.64, 0.12);
  const glint = gl < 0 ? "" : `<clipPath id="cp"><path d="M-34 -54H34Q34 -4 0 4Q-34 -4 -34 -54Z"/></clipPath><g clip-path="url(#cp)">${line(-60 + 130 * gl, -64, -84 + 130 * gl, 14, "#ffffff", 13, `opacity="0.85"`)}</g>`;
  out += shadow(128, F + 3, 66, F - a.y, a.q);
  const arms = keys(t, [[0.02, 146], [0.14, 118], [UP + 0.02, 164, fling], [0.32, 132], [0.4, 152], [CATCH + 0.03, 126], [0.62, 146], [0.95, 146]]);
  const wag = 12 * during(t, 0.62, 0.94, 0.05) * wave(t, 6);
  out += perform(m, t, { eyes: t > 0.08 && t < UP ? "strain" : t >= UP && t < CATCH ? "wide" : "happy", lookY: air ? -1.2 : 0, armL: arms + wag, armR: arms - wag, hatRot: 0, hatY: 0 });
  const tilt = air ? 360 * smooth(f) : (a.lean ?? 0) + 5 * wobble(t, CATCH, 0.2, 1.5);
  const shift = air ? 0 : headX(a) - 128;
  out += g({ x: 128 + shift, y: cupY - 13 * 0.9, rot: tilt, sx: 0.9 * (1 + jolt), sy: 0.9 * (1 - jolt) }, g({ y: 13 }, cup + glint));
  [[60, 70], [196, 60], [44, 124], [214, 118]].forEach(([x, y], i) => {
    const k = span(t, CATCH + 0.02 + (i % 2) * 0.16 + (i > 1 ? 0.06 : 0), 0.22);
    if (k >= 0) out += twinkle(x!, y!, 20 * Math.sin(Math.PI * k), i % 2 ? "#ffe9a3" : "#ffffff");
  });
  return out;
}

/** Fist pumps: left, right, then both with a jump. Every pump feeds the flame. */
function streak(t: number): string {
  let out = stage(t, { inner: "#c2442e", outer: "#3a0d1c", ray: 0.06, floor: "#6b1c26" });
  const BIG = 0.62;
  const heat = (u: number) => 0.45 * kick(u, 0.1, 0.2, 0.05) + 0.45 * kick(u, 0.32, 0.2, 0.05) + kick(u, BIG, 0.34, 0.06);
  const tongue = (k: number, c: string, ph: number, lag: number) => {
    const h = heat(t - lag);
    const a = 6 * wave(t, 3, ph);
    const b = 6 * wave(t, 4, ph);
    const body = path(`M${n(a)} ${n(-128 * k)}Q${n(26 * k + b)} ${n(-88 * k)} ${n(54 * k)} ${n(-62 * k + a)}Q${n(84 * k)} ${n(-14 * k)} ${n(46 * k)} 0H${n(-46 * k)}Q${n(-88 * k)} ${n(-20 * k)} ${n(-52 * k)} ${n(-70 * k - b)}Q${n(-34 * k)} ${n(-48 * k)} ${n(-26 * k)} ${n(-66 * k)}Q${n(-22 * k + b)} ${n(-98 * k)} ${n(a)} ${n(-128 * k)}Z`, c);
    return g({ sx: 1 + 0.05 * h, sy: 0.86 + 0.19 * h }, body);
  };
  out += g({ x: 128, y: F - 4 }, tongue(1.5, "#ff7a2f", 0, 0.05) + tongue(1.22, "#ffb03b", 0.3, 0.03) + tongue(0.82, "#ffe27a", 0.6, 0.01));
  // embers thrown up by the pumps
  for (let i = 0; i < 12; i++) {
    const k = span(t, i < 6 ? [0.12, 0.34][i % 2]! + i * 0.01 : BIG + 0.02 + (i - 6) * 0.012, 0.34);
    if (k < 0) continue;
    const side = i % 2 ? 1 : -1;
    out += circle(128 + side * (62 + ((i * 23) % 40) + 14 * fling(k)), 176 - 150 * fling(k) * (0.6 + ((i * 17) % 40) / 100), 6 * (1 - k), "#ffd66b");
  }
  const m: Motion = (u) => {
    const h = hop(u, 0.48, 0.44, 24, 0.17);
    return {
      x: 128, y: F - h.h, s: 0.98,
      q: h.q * keys(u, [[0, 1], [0.05, 0.92], [0.11, 1.05], [0.2, 1], [0.27, 0.92], [0.33, 1.05], [0.42, 1], [0.95, 1]]),
      lean: keys(u, [[0, 0], [0.05, 4], [0.11, -6], [0.2, -4], [0.27, -4], [0.33, 6], [0.42, 4], [0.52, 0], [0.95, 0]]),
    };
  };
  const a = m(t);
  const v = hop(t, 0.48, 0.44, 24).v;
  out += shadow(128, F + 3, 66, F - a.y, a.q);
  return out + perform(m, t, {
    eyes: t > 0.5 && t < 0.6 ? "strain" : "happy",
    armL: keys(t, [[0, 74], [0.05, 48], [0.11, 156, fling], [0.2, 148], [0.27, 70], [0.42, 66], [0.55, 36], [BIG, 154, fling], [0.78, 146], [0.92, 74]]),
    armR: keys(t, [[0, 74], [0.2, 66], [0.27, 48], [0.33, 156, fling], [0.42, 148], [0.55, 36], [BIG, 154, fling], [0.78, 146], [0.92, 74]]),
    dangle: 0, splay: 13 * Math.abs(v),
  });
}

// --- team: a conductor and its subagents ---------------------------------------

function plus(x: number, y: number): string {
  return circle(x, y, 19, "#ffffff") + stroke(`M${x - 8} ${y}H${x + 8}M${x} ${y - 8}V${y + 8}`, "#7a4fd0", 7);
}

const DIGITS: Record<string, string> = {
  "0": "M5 0C8.5 0 10 3 10 8S8.5 16 5 16 0 13 0 8 1.5 0 5 0Z", "1": "M2 3L6 0V16", "2": "M.5 4C.5 1.5 2.5 0 5 0S9.5 1.6 9.5 4.2C9.5 8 .5 11.5 .5 16H10",
  "3": "M.5 1.5C1.5 .5 3 0 5 0 8 0 9.3 1.7 9.3 3.8S7.5 7.4 4 7.4C7.8 7.4 10 9 10 11.7S8 16 5 16C2.8 16 1 15.2 0 13.8", "4": "M7.5 16V0L0 11H10.5",
  "5": "M9 0H1.5L1 7C2 6.2 3.4 5.8 5 5.8 8 5.8 10 7.8 10 10.8S8 16 5 16C2.8 16 1 15.2 0 13.8", "6": "M8.5 0C4 1.5 0 5.5 0 10.8 0 14 2 16 5 16S10 14 10 10.9 8 6 5 6C2.6 6 .8 7.4 .2 9.5",
  "7": "M0 0H10L4 16", "8": "M5 7.4C2.5 7.4 .8 5.8 .8 3.7S2.5 0 5 0 9.2 1.6 9.2 3.7 7.5 7.4 5 7.4ZM5 7.4C2 7.4 0 9.2 0 11.7S2 16 5 16 10 14.2 10 11.7 8 7.4 5 7.4Z",
  "9": "M1.5 16C6 14.5 10 10.5 10 5.2 10 2 8 0 5 0S0 2 0 5.1 2 10 5 10C7.4 10 9.2 8.6 9.8 6.5", "+": "M5 4V13M.5 8.5H9.5",
};

/** How many helpers there are, next to a tiny one: "3", or "12+". */
function tally(count: number, top = 12): string {
  const text = count > TEAM_MAX ? `${TEAM_MAX}+` : String(count);
  const w = 46 + text.length * 16;
  return rect(12, top, w, 34, "#ffffff", 17) + clawd({ x: 32, y: top + 27, s: 0.2 }, { skin: SKINS[1]! }) + [...text].map((c, i) => g({ x: 51 + i * 16, y: top + 9 }, stroke(DIGITS[c]!, "#5a35b0", 4.6))).join("");
}

interface Ring {
  rx: number;
  ry: number;
  cy: number;
  size: number;
}

/** The ring the helpers fly on. A crowd gets a wider one that lies lower, so nobody disappears behind Clawd. */
export function ring(count: number): Ring {
  const n = Math.min(TEAM_MAX, Math.max(1, count));
  const crowd = n > 6;
  return { rx: n <= 2 ? 90 : n <= 4 ? 94 : n <= 6 ? 98 : 103, ry: crowd ? 40 : 33, cy: crowd ? 192 : 188, size: n <= 2 ? 0.46 : n <= 4 ? 0.41 : n <= 6 ? 0.36 : n <= 8 ? 0.32 : n <= 10 ? 0.29 : 0.265 };
}

/** The angle after the share `u` of the way round. All fly at the same speed, so the gaps between them are equal at the narrow ends too. */
export function onRing(rx: number, ry: number, u: number): number {
  const STEPS = 360;
  let way = WAYS.get(rx * 1000 + ry);
  if (!way) {
    way = [0];
    for (let i = 1; i <= STEPS; i++) way.push(way[i - 1]! + Math.hypot(rx * Math.sin(((i - 0.5) / STEPS) * TAU), ry * Math.cos(((i - 0.5) / STEPS) * TAU)));
    WAYS.set(rx * 1000 + ry, way);
  }
  const goal = wrap(u) * way[STEPS]!;
  const i = Math.max(1, way.findIndex((w) => w >= goal));
  return ((i - 1 + (goal - way[i - 1]!) / (way[i]! - way[i - 1]!)) / STEPS) * TAU;
}
const WAYS = new Map<number, number[]>();

/** The helpers on their way round, the farthest first. `dim`: how visible that one is. */
function flock(t: number, N: number, { rx, ry, cy, size }: Ring, dim: number): Array<{ near: number; svg: string }> {
  return Array.from({ length: N }, (_, i) => {
    const at = (u: number) => {
      const th = onRing(rx, ry, i / N + u + 0.06);
      const near = (Math.sin(th) + 1) / 2;
      return { th, near, x: 128 + Math.cos(th) * rx, y: cy + Math.sin(th) * ry, z: 0.8 + 0.32 * near };
    };
    const beat = i * 0.382;
    // with seven the last one flies next to the first
    const skin = SKINS[1 + (N % 6 === 1 && i === N - 1 && i ? 2 : i % 6)]!;
    const m: Motion = (u) => {
      const p = at(u);
      return { x: p.x, y: p.y - 9 * size * (1 + wave(u, 4, beat)), s: size * p.z, rot: 7 * wave(u, 4, beat + 0.25) };
    };
    const p = at(t);
    let trail = "";
    for (let k = 1; k <= 4; k++) {
      const q = at(t - (0.017 + 0.011 * k) * (0.6 + size));
      trail += circle(q.x, q.y - 26 * size, (9 - k * 1.7) * size * p.z, skin.base, `opacity="${n(0.62 - k * 0.12)}"`);
    }
    const wink = wrap(0.1 + beat);
    const flap = 26 * wave(t, 8, beat);
    const body = perform(m, t, { skin, eyes: wave(t, 1, beat) > 0.75 ? "happy" : "open", blink: blinks(t, wink, wrap(wink + 0.45)), lookX: -0.8 * Math.cos(p.th), lookY: -0.6 * Math.sin(p.th), walk: t * 8 + beat, stride: -4 * Math.sin(p.th), armL: 96 + flap, armR: 96 - flap });
    return { near: p.near, svg: `<g opacity="${n(dim + (1 - dim) * Math.min(1, p.near * 1.6))}">${trail}${ellipse(p.x, p.y + 5, 50 * size * p.z, 9 * size, "#120833", `opacity="0.3"`)}${body}</g>` };
  }).sort((a, b) => a.near - b.near);
}

const orbit = ({ rx, ry, cy, size }: Ring, o: number): string => ellipse(128, cy - 6 * size, rx, ry, "none", `stroke="#ffffff" stroke-width="2.6" stroke-dasharray="2 9" stroke-linecap="round" opacity="${o}"`);

/** Clawd floats above the clouds and conducts with a star wand while the helpers circle round, small and dim behind, large and bright in front. */
function team(t: number, count: number): string {
  const N = Math.min(TEAM_MAX, Math.max(1, count));
  const way = ring(N);
  const crowd = N > 6;
  const mood: Mood = { inner: "#7650c9", outer: "#21124a", floor: "#50309a" };
  let out = stage(t, { ...mood, floor: undefined }, 214, false);
  out += circle(128, 122, 104, "#ffffff", `opacity="0.05"`) + circle(128, 122, 74, "#ffffff", `opacity="0.05"`);
  for (const [x, y, r, p] of [[104, 20, 5, 0], [214, 26, 7, 0.35], [242, 84, 5, 0.7], [14, 92, 5, 0.2], [62, 66, 4, 0.55], [178, 48, 4, 0.85], [236, 146, 4, 0.1], [20, 142, 4, 0.75]] as const) out += twinkle(x, y, r * (0.55 + 0.45 * wave01(t, 2, p)), "#efe6ff");
  const cloud = tint(mood).floor!;
  const puffs = (y: number, r: number, off: number, o: number) => `<g opacity="${o}">${Array.from({ length: 7 }, (_, i) => circle(off + i * 46, y + (i % 2) * 5, r, cloud)).join("")}${rect(0, y, 256, 80, cloud)}</g>`;
  out += puffs(232, 25, -18, 0.45) + puffs(247, 24, 4, 1);

  const items = flock(t, N, way, 0.62);
  out += orbit(way, 0.38);
  for (const it of items) if (it.near < 0.5) out += it.svg;

  const s = crowd ? 0.68 : 0.82;
  const lead: Motion = (u) => ({ x: 126, y: (crowd ? 131 : 153) - 5 * wave(u, 2), s, lean: 5 * wave(u, 2, 0.1), q: 1 + 0.02 * wave(u, 2, 0.25) });
  const arm = (u: number) => 142 + 14 * wave(u, 2);
  const tilt = (u: number) => -4 + 30 * wave(u, 2, 0.12);
  for (let i = 0; i < 4; i++) {
    const k = wrap(t * 2 + i / 4);
    out += twinkle(100 + i * 17 + 5 * wave(k, 1), lead(t).y + 3 + k * 24, 6 * Math.sin(k * Math.PI), i % 2 ? "#ffe08a" : "#e6d9ff");
  }
  const glow = 1 + 0.12 * wave(t, 4);
  const baton = g({ rot: tilt(t) }, line(0, 8, 0, -48, "#ffffff", 7) + circle(0, -56, 25 * glow, "#ffd66b", `opacity="0.28"`) + g({ y: -56, rot: 72 * t, sx: glow }, path(softStarPath(20, 9.5), "#ffd66b")));
  const happy = during(t, 0.52, 0.8, 0.04) > 0.5;
  const follow = Math.cos(onRing(way.rx, way.ry, t + 0.06));
  for (let k = 6; k >= 1; k--) {
    const u = t - k * 0.02;
    const hand = handAt(lead(u), { armR: arm(u), lean: lead(u).lean, squash: lead(u).q }, 1);
    const a = (tilt(u) * Math.PI) / 180;
    out += twinkle(hand.x + Math.sin(a) * 56 * s, hand.y - Math.cos(a) * 56 * s, (9 - k) * s, k % 2 ? "#ffe9a8" : "#ffffff", 1 - k * 0.12);
  }
  out += perform(lead, t, { eyes: happy ? "happy" : "open", blink: blinks(t, 0.14, 0.9), lookX: 0.8 * follow, lookY: 0.5, armL: 82 + 18 * wave(t, 2, 0.5), armR: arm(t), holdR: baton, dangle: 5 * wave(t, 2, 0.2) });
  for (const it of items) if (it.near >= 0.5) out += it.svg;
  return out + tally(count);
}

// --- several sessions at once: a Clawd pyramid -----------------------------------

const ROWS: Record<number, number[]> = { 2: [2], 3: [2, 1], 4: [3, 1], 5: [3, 2], 6: [3, 2, 1] };

/** The top one jumps; the landing runs down through the pyramid. A pair high-fives instead. Their subagents circle in the sky behind them. */
function multi(t: number, count: number, helpers = 0): string {
  const N = Math.min(MULTI_MAX, Math.max(2, count));
  let out = stage(t, { inner: "#a8437f", outer: "#3a1036", ray: 0.07, floor: "#6b2358" }, 214, !helpers);
  if (helpers) {
    const crowd = Math.min(TEAM_MAX, helpers);
    const way: Ring = { rx: 106, ry: 33, cy: 92, size: crowd <= 4 ? 0.33 : crowd <= 8 ? 0.29 : 0.25 };
    out += orbit(way, 0.3) + `<g opacity="0.86">${flock(t, crowd, way, 0.6).map((x) => x.svg).join("")}</g>`;
    // the tasks do their act twice while the helpers go round once
    t = wrap(t * 2);
    sec /= 2;
  }
  const number = helpers ? tally(helpers, 218) : "";
  const rows = ROWS[N]!;
  if (N === 2) return out + highFive(t) + number;
  const s = rows[0] === 3 ? 0.58 : 0.78;
  const gap = 142 * s;
  const HIT = 0.6;
  const top = rows.length - 1;
  // heave before the jump, and the landing arriving one row later each time
  const give = (u: number, r: number, i: number) => {
    const late = (top - r) * 0.035 + i * 0.018;
    return 1 - 0.07 * during(u, 0.2, 0.34, 0.07) - 0.16 * kick(u, HIT + late, 0.13, 0.03) + 0.06 * during(u, HIT + 0.13 + late, HIT + 0.3 + late, 0.08);
  };
  const stand = (u: number, r: number): number => (r === 0 ? F : stand(u, r - 1) - 90 * s * give(u, r - 1, 0.5));
  let idx = 0;
  rows.forEach((c, r) => {
    for (let i = 0; i < c; i++) {
      const id = idx++;
      const x = 128 + (i - (c - 1) / 2) * gap;
      const crown = r === top;
      const jump = (u: number) => (crown ? hop(u, 0.24 + i * 0.05, 0.46, rows.length === 3 ? 26 : 36, 0.15) : { h: 0, q: give(u, r, i), v: 0 });
      const m: Motion = (u) => ({ x: x + r * 2.5 * wave(u, 1), y: stand(u, r) - jump(u).h, s, q: jump(u).q, rot: (1 + r) * 1.2 * wave(u, 1, -0.06 * r) + (crown ? 7 * keys(u, [[0.3, 0], [0.42, 1], [0.54, -1], [0.62, 0]]) : 0) });
      const j = jump(t);
      const own = wrap(0.08 + id * 0.27);
      const wink = own > 0.2 && own < 0.75 ? own + 0.55 : own;
      const effort = !crown && t > 0.2 && t < 0.36;
      const oof = !crown && t > HIT + 0.02 && t < HIT + 0.14 + (top - r) * 0.035;
      if (r === 0) out += shadow(x, F + 3, 60 * s, 0, give(t, 0, i));
      const cheer = during(t, 0.36 + i * 0.05, 0.6 + i * 0.05, 0.05);
      const lateCheer = during(t, 0.76 + id * 0.02, 0.94 + id * 0.01, 0.05);
      out += perform(m, t, {
        skin: SKINS[id % SKINS.length], eyes: crown ? (t > 0.26 && t < 0.35 ? "strain" : "happy") : effort || oof ? "strain" : lateCheer > 0.3 && id % 2 === 0 ? "happy" : "open",
        blink: blinks(t, wink, wrap(wink + 0.1)), lookX: crown ? 0 : keys(t, [[own, 0.8], [wrap(own + 0.5), -0.8]].sort((a, b) => a[0]! - b[0]!) as Key[]), lookY: crown ? 0 : -0.9 * during(t, 0.36, 0.6, 0.06),
        armL: crown ? 104 + 46 * cheer + 12 * wave(t, 3, i * 0.4) : 84 + (id % 2 ? 0 : 60 * lateCheer), armR: crown ? 104 + 46 * cheer - 12 * wave(t, 3, i * 0.4) : 84 + (id % 2 ? 60 * lateCheer : 0),
        dangle: crown ? 12 * j.v : 0, splay: crown ? 12 * Math.abs(j.v) : 0,
      });
    }
  });
  if (count > MULTI_MAX) out += helpers ? plus(229, 235) : plus(30, 92);
  return out + number;
}

/** Two of them: wind up, leap together, slap hands in the air, bounce apart. */
function highFive(t: number): string {
  const CLAP = 0.49;
  let out = "";
  [-1, 1].forEach((side, i) => {
    const jump = (u: number) => hop(u, 0.24 + i * 0.015, 0.47, i ? 30 : 34, 0.16);
    const m: Motion = (u) => ({
      x: 128 + side * keys(u, [[0.02, 63], [0.2, 66], [0.32, 68], [CLAP - 0.02, 58, drop], [CLAP + 0.01, 58], [CLAP + 0.12, 70, fling], [0.72, 69], [0.9, 63]]), y: F - jump(u).h, s: 0.76, q: jump(u).q * (1 + 0.02 * wave(u, 2, i * 0.3)),
      rot: side * keys(u, [[0.02, 0], [0.3, 7], [CLAP - 0.03, -8], [CLAP + 0.03, 6, fling], [0.66, 3], [0.8, 0]]),
    });
    const a = m(t);
    const inner = keys(t, [[0.02, 72], [0.2, 72], [0.33, 40], [CLAP - 0.02, 136, drop], [CLAP + 0.02, 132], [0.62, 146], [0.8, 72]]);
    const outer = keys(t, [[0.02, 72], [0.33, 110], [CLAP, 60], [0.62, 120], [0.72, 134], [0.86, 134], [0.95, 72]]) + 14 * during(t, 0.72, 0.92, 0.05) * wave(t, 7, i * 0.5);
    out += shadow(a.x, F + 3, 46, F - a.y, a.q);
    out += perform(m, t, { skin: SKINS[i], eyes: t > 0.3 && t < CLAP ? "wide" : t >= CLAP && t < 0.92 ? "happy" : "open", blink: blinks(t, i ? 0.12 : 0.05, i ? 0.95 : 0.2), lookX: -side * keys(t, [[0.02, 0.2], [0.14, 1], [0.6, 1], [0.9, 0.2]]), armL: side < 0 ? outer : inner, armR: side < 0 ? inner : outer, dangle: side * -10 * jump(t).v, splay: 10 * Math.abs(jump(t).v) });
  });
  const k = span(t, CLAP - 0.01, 0.2);
  if (k >= 0) {
    out += twinkle(128, 96, 30 * Math.sin(Math.PI * k ** 0.6), "#fff2b8");
    for (let i = 0; i < 7; i++) {
      const a = -Math.PI + (i * Math.PI) / 6;
      out += line(128 + Math.cos(a) * (24 + 22 * fling(k)), 92 + Math.sin(a) * (24 + 22 * fling(k)), 128 + Math.cos(a) * (32 + 32 * fling(k)), 92 + Math.sin(a) * (32 + 32 * fling(k)), i % 2 ? "#ffd98a" : "#ffffff", 5 * (1 - k));
    }
  }
  return out;
}

// ---------------------------------------------------------------------------

export type ArtId = Scene | `team-${number}` | `multi-${number}` | `multi-${number}-${number}`;

/** One picture per number; the one after the largest, team-13 or multi-7, means "more than that" (with a plus badge). */
export const teamArt = (count: number): ArtId => `team-${Math.max(1, Math.min(TEAM_MAX + 1, count))}`;
export const multiArt = (count: number): ArtId => `multi-${Math.max(2, Math.min(MULTI_MAX + 1, count))}`;

/** Several sessions and all their subagents: "multi-3-5". */
export const crewArt = (tasks: number, helpers: number): ArtId => `multi-${Math.max(2, Math.min(MULTI_MAX + 1, tasks))}-${Math.max(1, Math.min(TEAM_MAX + 1, helpers))}`;

export const ALL_ART: ArtId[] = [
  ...SCENES,
  ...Array.from({ length: TEAM_MAX + 1 }, (_, i) => teamArt(i + 1)),
  ...Array.from({ length: MULTI_MAX }, (_, i) => multiArt(i + 2)),
  ...Array.from({ length: MULTI_MAX * (TEAM_MAX + 1) }, (_, i) => crewArt(2 + Math.floor(i / (TEAM_MAX + 1)), 1 + (i % (TEAM_MAX + 1)))),
];

export const COSTUMES = ["opus", "sonnet", "haiku", "fable"] as const;
/** Scenes with their own hat, or where Clawd is very small, are the same for everyone. */
const SHARED = new Set<string>(["idle", "done", "tools", "shipping", "building", "record", "streak"]);
export const hasCostume = (id: ArtId): boolean => !SHARED.has(id) && !id.startsWith("multi");
/** Path of this image in the pack: "night/coding-opus.gif" */
export const artPath = (id: ArtId, th: Theme, costume: Costume | null): string => `${th}/${id}${costume && hasCostume(id) ? `-${costume}` : ""}.gif`;

const TIMING: Record<Scene, [seconds: number, fps: number]> = {
  idle: [4, 12],
  thinking: [4, 15],
  writing: [4, 20],
  coding: [3.4, 20],
  terminal: [3.4, 20],
  testing: [3.6, 20],
  building: [4.2, 20],
  installing: [3.8, 20],
  reading: [4, 16],
  web: [3.6, 20],
  shipping: [3.4, 20],
  tools: [3.2, 20],
  waiting: [3.8, 16],
  done: [2.4, 20],
  error: [3.6, 20],
  record: [3.4, 18],
  streak: [3, 20],
};

export function timing(id: ArtId): { seconds: number; fps: number } {
  const [seconds, fps] = id.startsWith("team") ? [4.8, 15] : id.startsWith("multi") ? (id.split("-")[2] ? [6, 15] : [3.2, 20]) : TIMING[id as Scene];
  return { seconds, fps };
}

const DRAW: Record<Scene, (t: number) => string> = { idle, thinking, writing, coding, terminal, testing, building, installing, reading, web, shipping, tools, waiting, done, error, record, streak };

export function renderFrame(id: ArtId, t: number, size = 256, th: Theme = "day", costume: Costume | null = null): string {
  t = wrap(t);
  theme = th;
  sec = timing(id).seconds;
  dress(costume, th === "snow");
  const [kind, num, helpers = 0] = id.split("-");
  const body = kind === "team" ? team(t, Number(num)) : kind === "multi" ? multi(t, Number(num), Number(helpers)) : DRAW[id as Scene](t);
  return svgDoc(size, body + foreground(id, t));
}

/** Small badge: the Claude spark on Clawd orange. */
export function badgeSvg(size = 256): string {
  return svgDoc(size, `<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ec8f6a"/><stop offset="1" stop-color="#cf6543"/></linearGradient></defs>` + rect(0, 0, 256, 256, "url(#b)") + spark(128, 128, 164, 0, "#fff6ec"));
}

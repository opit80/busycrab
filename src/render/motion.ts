// Animation helpers. Every function takes a loop phase and wraps it, so it may be sampled at t - delay
// (that is how follow-through is made) and always closes on itself.

import { clamp } from "./svg.ts";

export const wrap = (t: number): number => t - Math.floor(t);

export type Ease = (k: number) => number;
/** Slow in, slow out: zero speed at both ends, so two equal keys in a row are a true hold. */
export const smooth: Ease = (k) => k * k * (3 - 2 * k);
/** Accelerates into the key: falls, slams. */
export const drop: Ease = (k) => k * k;
/** Leaves fast and arrives softly: throws, recoils. */
export const fling: Ease = (k) => 1 - (1 - k) ** 3;
/** Overshoots the key and comes back. */
export const back: Ease = (k) => 1 + 2.7 * (k - 1) ** 3 + 1.7 * (k - 1) ** 2;
export const linear: Ease = (k) => k;

/** [phase, value, ease used to arrive at this key] */
export type Key = [number, number, Ease?];

/** Looping keyframes: the last key leads back to the first one. */
export function keys(t: number, list: Key[]): number {
  const p = wrap(t);
  let i = list.findIndex((k) => k[0] > p);
  if (i < 0) i = list.length;
  const a = i === 0 ? list[list.length - 1]! : list[i - 1]!;
  const b = i === list.length ? list[0]! : list[i]!;
  const from = i === 0 ? a[0] - 1 : a[0];
  const to = i === list.length ? b[0] + 1 : b[0];
  const k = to === from ? 1 : (p - from) / (to - from);
  return a[1] + (b[1] - a[1]) * (b[2] ?? smooth)(k);
}

/** Keyframes that do not loop: the first and last value hold outside the list. */
export function track(p: number, list: Key[]): number {
  const i = list.findIndex((k) => k[0] > p);
  if (i === 0) return list[0]![1];
  if (i < 0) return list[list.length - 1]![1];
  const a = list[i - 1]!;
  const b = list[i]!;
  return a[1] + (b[1] - a[1]) * (b[2] ?? smooth)((p - a[0]) / (b[0] - a[0]));
}

/** Progress 0..1 through [from, from + len); -1 outside. */
export const span = (t: number, from: number, len: number): number => {
  const k = wrap(t - from) / len;
  return k < 1 ? k : -1;
};

/** 1 between a and b with soft shoulders, 0 elsewhere. */
export const during = (t: number, a: number, b: number, fade = 0.05): number => {
  const k = wrap(t - a);
  const len = b - a;
  return k > len ? 0 : smooth(clamp(Math.min(k, len - k) / fade));
};

/** Damped oscillation started by an impact at `at`; completely gone after `len`. */
export const wobble = (t: number, at: number, len: number, cycles = 2): number => {
  const k = span(t, at, len);
  return k < 0 ? 0 : Math.sin(Math.PI * 2 * cycles * k) * (1 - k) ** 2;
};

/** Impact kick: jumps to 1 at `at` and dies out over `len`. */
export const kick = (t: number, at: number, len: number, rise = 0.02): number => {
  const k = wrap(t - at + rise);
  return k < rise ? k / rise : k < len + rise ? (1 - (k - rise) / len) ** 2 : 0;
};

export const arc = (k: number): number => (k <= 0 || k >= 1 ? 0 : 4 * k * (1 - k));

export interface Hop {
  /** Height above the ground. */
  h: number;
  /** Squash (<1) or stretch (>1). */
  q: number;
  /** Vertical speed, 1 at take-off and -1 at touchdown, 0 on the ground. */
  v: number;
}

const HOP_Q: Key[] = [[0, 0], [0.2, -1], [0.3, 0.75, fling], [0.5, 0], [0.7, 0.6], [0.78, -1.1, fling], [0.9, 0.35], [1, 0]];
/** A whole jump: crouch, take-off stretch, ballistic flight, landing squash, settle. */
export function hop(t: number, at: number, len: number, height: number, amount = 0.15): Hop {
  const k = span(t, at, len);
  if (k < 0) return { h: 0, q: 1, v: 0 };
  const air = (k - 0.27) / 0.45;
  return { h: height * arc(air), q: 1 + amount * track(k, HOP_Q), v: air > 0 && air < 1 ? 1 - 2 * air : 0 };
}

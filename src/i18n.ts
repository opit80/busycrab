// Languages. To add one: copy src/locales/en.ts, translate it, and register it below.
import en from "./locales/en.ts";
import tr from "./locales/tr.ts";
import de from "./locales/de.ts";
import es from "./locales/es.ts";
import fr from "./locales/fr.ts";
import it from "./locales/it.ts";
import pt from "./locales/pt.ts";
import nl from "./locales/nl.ts";
import pl from "./locales/pl.ts";
import ru from "./locales/ru.ts";
import uk from "./locales/uk.ts";
import id from "./locales/id.ts";
import vi from "./locales/vi.ts";
import ja from "./locales/ja.ts";
import ko from "./locales/ko.ts";
import zh from "./locales/zh.ts";
import type { Scene } from "./render/scenes.ts";

/** One string, or one per plural category of the language (Intl.PluralRules). */
export type Plural = string | ({ other: string } & Partial<Record<Intl.LDMLPluralRule, string>>);

export interface Locale {
  /** The language's own name. */
  name: string;
  scene: Record<Scene, string>;
  team: Plural;
  multi: Plural;
  agents: Plural;
  sessions: Plural;
  /** Sessions that wait for the user while agents work in another one. */
  asking: Plural;
  open: Plural;
  streak: Plural;
  days: Plural;
  layout: { edit: string; done: string; hidden: string; restore: string; hide: string; show: string; width: string; status: string; rank: string; calendar: string; highlights: string };
  /** Preview and settings of single states. */
  states: { preview: string; now: string; text: string; background: string; none: string; day: string; morning: string; night: string; snow: string; shown: string; reset: string; off: string; all: string; one: string; turns: string; back: string; next: string };
  /** What the switches of the look do. */
  looks: Record<"costumes" | "themes" | "celebrate" | "showRank", string>;
  steps: string;
  /** How long the only task has taken; {t} is "12 min". */
  task: string;
  tokens: string;
  today: string;
  last24: string;
  playing: string;
  trenchcoat: string;
  streakSub: string;
  /** Same order as MUSING_EMOJI in card.ts. */
  musing: string[];
  panel: Record<
    | "closed"
    | "live"
    | "waiting"
    | "hidden"
    | "snoozed"
    | "left"
    | "clickToShow"
    | "account"
    | "cardLive"
    | "onceOpen"
    | "showNow"
    | "hideHour"
    | "showCard"
    | "statTime"
    | "statStreak"
    | "groupCard"
    | "groupLook"
    | "groupGeneral"
    | "friends"
    | "autostart"
    | "settings"
    | "quit"
    | "language"
    | "system"
    | "showProgress"
    | "showTokens"
    | "showTime"
    | "showLines"
    | "showProject"
    | "themes"
    | "costumes"
    | "celebrate"
    | "tone"
    | "plain"
    | "playful"
    | "chaotic"
    | "edit"
    | "cardTitle"
    | "ownLine"
    | "statusTexts"
    | "reset"
    | "showCost"
    | "showModel",
    string
  >;
  /** Desktop app. */
  app: Record<"open" | "card" | "animations" | "doctor" | "check" | "healthy" | "variables", string>;
  /** Statistics page. */
  stats: Record<"title" | "allTime" | "bestDay" | "busiest" | "week" | "models" | "byDay" | "byHour" | "average" | "change" | "activeDays" | "less" | "more" | "other", string>;
  /** Same order as RANKS in rank.ts. */
  ranks: string[];
  /** Titles for the "chaotic" tone. */
  chaos: Partial<Record<Scene, string>>;
}

export const LOCALES = { en, tr, de, es, fr, it, pt, nl, pl, ru, uk, id, vi, ja, ko, zh };
export type Lang = keyof typeof LOCALES;
export const LANGS = Object.keys(LOCALES) as Lang[];

/** "pt-BR", "zh_CN.UTF-8", "TR" → a supported language, otherwise null. */
export function matchLang(tag: string | undefined): Lang | null {
  const base = tag?.toLowerCase().split(/[-_.@]/)[0];
  return LANGS.find((l) => l === base) ?? null;
}

/** The system language. The tray passes the Windows display language in BUSYCRAB_LANG. */
export function systemLang(env: NodeJS.ProcessEnv = process.env): Lang {
  const tag = env.BUSYCRAB_LANG || env.LC_ALL || env.LC_MESSAGES || env.LANG || Intl.DateTimeFormat().resolvedOptions().locale;
  return matchLang(tag) ?? "en";
}

export const resolveLang = (lang: Lang | "auto"): Lang => (lang === "auto" ? systemLang() : lang);

export const fill = (text: string, values: Record<string, string | number>): string => text.replace(/\{(\w+)\}/g, (all, k: string) => String(values[k] ?? all));

const INTL: Partial<Record<Lang, string>> = { pt: "pt-BR", zh: "zh-CN" };

/** Strings plus the number, plural and time rules of one language. */
export class Tongue {
  readonly t: Locale;
  readonly lang: Lang;
  readonly #tag: string;
  /** They take far longer to make than to use. */
  readonly #formats = new Map<string, Intl.NumberFormat>();
  #plurals: Intl.PluralRules | null = null;

  constructor(lang: Lang) {
    this.lang = lang;
    this.t = LOCALES[lang];
    this.#tag = INTL[lang] ?? lang;
  }

  #format(options: Intl.NumberFormatOptions = {}): Intl.NumberFormat {
    const key = JSON.stringify(options);
    let format = this.#formats.get(key);
    if (!format) this.#formats.set(key, (format = new Intl.NumberFormat(this.#tag, options)));
    return format;
  }

  /** `shown` stands in the text in place of the number: "+3". */
  plural(p: Plural, n: number, shown: string | number = n): string {
    return fill(typeof p === "string" ? p : (p[(this.#plurals ??= new Intl.PluralRules(this.#tag)).select(n)] ?? p.other), { n: shown });
  }

  /** 5.32B, "5,32 milyar", 53.2億 … split so the panel can show the unit on its own line. */
  compact(n: number): { value: string; unit: string; text: string } {
    const parts = this.#format({ notation: "compact", compactDisplay: this.lang === "tr" ? "long" : "short", maximumSignificantDigits: 3 }).formatToParts(n);
    const unit = parts.find((p) => p.type === "compact")?.value ?? "";
    const value = parts.filter((p) => p.type !== "compact" && p.type !== "literal").map((p) => p.value).join("");
    return { value, unit, text: parts.map((p) => p.value).join("").replace(/\s+/g, " ") };
  }

  number(n: number): string {
    return this.#format().format(n);
  }

  date(at: Date, style: Intl.DateTimeFormatOptions): string {
    return new Intl.DateTimeFormat(this.#tag, style).format(at);
  }

  /** "$4.20", "$412"; cents only below 100 dollars. */
  usd(n: number): string {
    return this.#format({ style: "currency", currency: "USD", currencyDisplay: "narrowSymbol", minimumFractionDigits: n < 100 ? 2 : 0, maximumFractionDigits: n < 100 ? 2 : 0 }).format(n).replace(/\s+/g, " ");
  }

  signedPercent(ratio: number): string {
    return this.#format({ style: "percent", signDisplay: "exceptZero", maximumFractionDigits: 0 }).format(ratio).replace(/\s+/g, " ");
  }

  hours(n: number): string {
    return this.#format({ style: "unit", unit: "hour", unitDisplay: "long" }).format(n);
  }

  days(n: number): string {
    return this.#format({ style: "unit", unit: "day", unitDisplay: "long" }).format(n);
  }

  duration(minutes: number): string {
    const unit = (n: number, u: "hour" | "minute") =>
      this.#format({ style: "unit", unit: u, unitDisplay: this.lang === "en" ? "narrow" : "short" }).format(n).replace(/\s+/g, " ").replace(/\.$/, "");
    const h = Math.floor(minutes / 60);
    return [h ? unit(h, "hour") : "", minutes % 60 || !h ? unit(minutes % 60, "minute") : ""].filter(Boolean).join(" ");
  }

  clock(at: number): string {
    return new Date(at).toLocaleTimeString(this.#tag, { hour: "2-digit", minute: "2-digit" });
  }
}

const cache = new Map<Lang, Tongue>();
export function tongue(lang: Lang | "auto"): Tongue {
  const id = resolveLang(lang);
  let t = cache.get(id);
  if (!t) cache.set(id, (t = new Tongue(id)));
  return t;
}

import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync, rmSync, utimesSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import os, { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { artUrl, bar, type Card, decide, modelName, plain, themeAt, toActivity } from "../src/card.ts";
import { type LiveSession, SessionReader, type Snapshot } from "../src/claude/sessions.ts";
import { classifyCommand, classifyTool, Plan, Transcript } from "../src/claude/transcript.ts";
import { Celebrations, isMilestone } from "../src/celebrate.ts";
import { costOf } from "../src/claude/price.ts";
import { dayKey, type History, type Usage, UsageScanner } from "../src/claude/usage.ts";
import { statsView, ticks } from "../src/stats.ts";
import { rankOf } from "../src/rank.ts";
import { DOCTOR } from "../src/doctor-text.ts";
import { type Config, DEFAULTS, mergeConfig } from "../src/config.ts";
import { Steady } from "../src/daemon.ts";
import type { DiscordIpc } from "../src/discord/ipc.ts";
import { PresenceClient } from "../src/discord/presence.ts";
import { LANGS, LOCALES, systemLang, Tongue } from "../src/i18n.ts";
import { autostartEnabled, isHidden, panelFor, patchFor, setAutostart } from "../src/menu.ts";
import { ALL_ART, onRing, renderFrame, ring, TEAM_MAX, THEMES } from "../src/render/scenes.ts";

// sessions from before the computer started do not count, and a CI machine has only just started
os.uptime = () => 86_400;
syncBuiltinESMExports();

const tmp = () => mkdtempSync(join(tmpdir(), "crpc-"));
const now = new Date(2026, 5, 10, 14).getTime();
const iso = (ms: number) => new Date(ms).toISOString();
const asst = (blocks: unknown[], ms = now, extra = {}, usage = {}) =>
  JSON.stringify({ type: "assistant", timestamp: iso(ms), ...extra, message: { id: "msg_1", model: "claude-opus-5-6", content: blocks, usage } }) + "\n";
const tool = (id: string, name: string, input = {}) => ({ type: "tool_use", id, name, input });
const result = (id: string, ms = now) => JSON.stringify({ type: "user", timestamp: iso(ms), message: { content: [{ type: "tool_result", tool_use_id: id }] } }) + "\n";

const session = (o: Partial<LiveSession> = {}): LiveSession => ({ id: "a", active: true, scene: "coding", model: "claude-opus-5-6", since: now - 5000, agents: [], project: "secret-project", progress: null, ...o });
const snap = (sessions: LiveSession[], o: Partial<Snapshot> = {}): Snapshot => ({ sessions, firstStart: now - 1e6, outcome: null, lastModel: "claude-opus-5-6", ...o });
const usage: Usage = { month: 5.32e9, today: 4.43e8, output: 1, streak: 12, record: 1.1e9, total: 2.33e10, last24: { tokens: 4.43e8, cost: 412.4, minutes: 380, added: 1204, removed: 310 } };

const TR_CFG: Config = { ...DEFAULTS, lang: "tr", cardLang: "tr", tone: "playful" };

test("commands and tools map to the right scene", () => {
  assert.equal(classifyCommand("npm test"), "testing");
  assert.equal(classifyCommand("npx tsc --noEmit"), "testing");
  assert.equal(classifyCommand('git commit -m "x" && git push'), "shipping");
  assert.equal(classifyCommand("cd /x && grep -n foo bar"), "reading");
  assert.equal(classifyCommand("git status"), "reading");
  assert.equal(classifyCommand("cat > a.ts <<'E'\nnpm test\ngit push\nE\n"), "coding");
  assert.equal(classifyCommand("cat > a.ts <<'E'\nfoo\nE\nnpm test"), "testing");
  assert.equal(classifyCommand("ffmpeg -i a b"), "terminal");
  assert.equal(classifyCommand("npm install react"), "installing");
  assert.equal(classifyCommand("npm ci"), "installing");
  assert.equal(classifyCommand("npm run build"), "building");
  assert.equal(classifyCommand("cargo build --release"), "building");
  assert.equal(classifyCommand("npm run dev"), "terminal");
  // questions about branches and tags ship nothing
  for (const c of ["git merge-base main HEAD", "git -C /x merge-tree --write-tree a b", "git tag -l", "git tag --sort=-creatordate | head", "git tag", "git tag | tail -1"]) assert.equal(classifyCommand(c), "terminal", c);
  for (const c of ["git tag v1.0.0", 'git tag -a v1 -m "x"', "git tag -f v1", "git merge --ff-only x", "git -C /x push"]) assert.equal(classifyCommand(c), "shipping", c);
  // a word that is only looked for is not a command
  assert.equal(classifyCommand('grep -n "vitest|git push" package.json | head'), "reading");
  assert.equal(classifyCommand("grep -c tsc a.json; npm run build"), "building");
  assert.equal(classifyCommand('echo "npm test" && npm ci'), "installing");
  assert.equal(classifyTool("Edit"), "coding");
  assert.equal(classifyTool("mcp__Claude_Browser__navigate"), "web");
  assert.equal(classifyTool("mcp__ccd_turn__update_plan"), null);
  assert.equal(classifyTool("AskUserQuestion"), "waiting");
  assert.equal(classifyTool("mcp__figma__get"), "tools");
});

test("transcript: running tool, sticky scene, half a line, interruption", () => {
  const f = join(tmp(), "t.jsonl");
  writeFileSync(f, asst([tool("1", "Edit")]));
  const t = new Transcript(f);
  t.poll();
  assert.equal(t.scene(now + 60_000), "coding");
  assert.equal(t.model, "claude-opus-5-6");
  appendFileSync(f, result("1"));
  t.poll();
  assert.equal(t.scene(now + 1000), "coding");
  assert.equal(t.scene(now + 60_000), "thinking");
  const line = asst([tool("2", "AskUserQuestion")]);
  appendFileSync(f, line.slice(0, 40));
  t.poll();
  assert.equal(t.scene(now + 60_000), "thinking");
  appendFileSync(f, line.slice(40));
  t.poll();
  assert.equal(t.scene(now), "waiting");
  appendFileSync(f, JSON.stringify({ type: "user", timestamp: iso(now), message: { content: "[Request interrupted by user]" } }) + "\n");
  t.poll();
  assert.equal(t.interrupted, true);
  assert.equal(t.scene(now), "thinking");
});

test("sessions: subagents, end, error and dead processes", () => {
  const home = tmp();
  const proj = join(home, "projects", "p");
  mkdirSync(join(proj, "s1", "subagents"), { recursive: true });
  mkdirSync(join(home, "sessions"));
  const put = (pid: number, id: string, status: string) =>
    writeFileSync(join(home, "sessions", `${pid}.json`), JSON.stringify({ pid, sessionId: id, cwd: "C:\\x\\demo", startedAt: now - 1000, status, promptedAt: now - 500 }));
  put(1, "s1", "busy");
  put(2, "olu", "busy");
  writeFileSync(join(proj, "s1.jsonl"), asst([tool("1", "Read")]));
  writeFileSync(join(proj, "s1", "subagents", "agent-1.jsonl"), "");
  writeFileSync(join(proj, "s1", "subagents", "agent-1.meta.json"), JSON.stringify({ model: "claude-haiku-5-5" }));
  const r = new SessionReader(home, (pid) => pid === 1);
  let s = r.read(now);
  assert.equal(s.sessions.length, 1);
  assert.deepEqual(s.sessions[0]!.agents, ["claude-haiku-5-5"]);
  assert.equal(s.sessions[0]!.scene, "reading");
  assert.equal(s.outcome, null);
  writeFileSync(join(proj, "s1", "subagents", "agent-1.meta.json"), JSON.stringify({ finished: true }));
  put(1, "s1", "idle");
  s = r.read(now + 1000);
  assert.equal(s.outcome?.kind, "done");
  put(1, "s1", "busy");
  r.read(now + 2000);
  appendFileSync(join(proj, "s1.jsonl"), asst([], now + 2500, { isApiErrorMessage: true }));
  put(1, "s1", "idle");
  assert.equal(r.read(now + 3000).outcome?.kind, "error");
});

test("sessions that Claude Code does not list are found by their transcript", () => {
  const home = tmp();
  const proj = join(home, "projects", "p");
  mkdirSync(proj, { recursive: true });
  mkdirSync(join(home, "sessions"));
  const f = join(proj, "u1.jsonl");
  const say = (at: number, text: string) => JSON.stringify({ type: "user", timestamp: iso(at), message: { content: text } }) + "\n";
  const r = new SessionReader(home, (pid) => pid === 1);
  writeFileSync(f, say(now, "do it") + asst([tool("1", "Edit")], now));
  let s = r.read(now + 1000);
  assert.deepEqual(s.sessions.map((x) => [x.id, x.active, x.scene, x.model, x.since]), [["u1", true, "coding", "claude-opus-5-6", now]]);
  // the end of the turn is the end of the work
  appendFileSync(f, result("1") + asst([{ type: "text", text: "done" }], now + 2000).replace('"id":"msg_1"', '"id":"msg_1","stop_reason":"end_turn"'));
  s = r.read(now + 3000);
  assert.deepEqual([s.sessions.length, s.outcome?.kind], [0, "done"]);
  // a turn that was cut off does not stay forever
  appendFileSync(f, say(now + 4000, "again"));
  assert.equal(r.read(now + 5000).sessions.length, 1);
  assert.equal(r.read(now + 4000 + 11 * 60_000).sessions.length, 0);

  // listed without a status: the transcript decides
  const put = (pid: number) => writeFileSync(join(home, "sessions", `${pid}.json`), JSON.stringify({ pid, sessionId: "s1", cwd: "C:\\x", startedAt: now - 1000 }));
  put(1);
  writeFileSync(join(proj, "s1.jsonl"), say(now, "do it"));
  const r2 = new SessionReader(home, (pid) => pid === 1);
  assert.deepEqual(r2.read(now + 1000).sessions.find((x) => x.id === "s1")?.active, true);
  // closed in the middle of its work: gone at once, although its transcript has no end
  rmSync(join(home, "sessions", "1.json"));
  assert.equal(r2.read(now + 12_000).sessions.find((x) => x.id === "s1"), undefined);
  put(2);
  assert.equal(new SessionReader(home, () => false).read(now + 8000).sessions.find((x) => x.id === "s1"), undefined);
});

test("SSH sessions: the desktop app's record says when they work", () => {
  const home = tmp();
  const app = tmp();
  const dir = join(app, "claude-code-sessions", "account", "org");
  mkdirSync(dir, { recursive: true });
  const put = (o: object, at: number, name = "local_1") => {
    const f = join(dir, `${name}.json`);
    writeFileSync(f, JSON.stringify({ cliSessionId: "r1", cwd: "/srv/demo", model: "claude-opus-5-6", isArchived: false, sshConfig: { sshHost: "h" }, sshRemoteProcessId: "p", ...o }));
    utimesSync(f, at / 1000, at / 1000);
  };
  const appStart = now - 60_000;
  const reader = () => new SessionReader(home, () => true, () => [app]);
  const r = reader();
  const seen = (at: number, start: number | null = appStart) => r.read(at, start).sessions.map((x) => [x.id, x.active, x.scene, x.since]);

  // no transcript has arrived yet
  put({ lastTurnEdgeAt: now, latestUserFrameAt: now + 23_000, sshReattach: { midTurn: true } }, now); // latestUserFrameAt is in the time of the other computer
  assert.deepEqual(r.read(now + 1000, appStart).sessions, [{ id: "r1", active: true, scene: "thinking", model: "claude-opus-5-6", since: now, agents: [], project: "demo", progress: null }]);

  // the copy of the transcript fills in what it does; the clock of the other computer is ahead
  const copy = join(home, "projects", "ssh-r1");
  mkdirSync(copy, { recursive: true });
  const say = (at: number, text: string) => JSON.stringify({ type: "user", timestamp: iso(at), message: { content: text } }) + "\n";
  writeFileSync(join(copy, "r1.jsonl"), say(now + 10_000, "do it") + asst([tool("1", "Edit")], now + 11_000));
  assert.deepEqual(seen(now + 5000), [["r1", true, "coding", now]]);

  // the end is in the record before it is in the transcript
  put({ lastTurnEdgeAt: now + 8000, latestUserFrameAt: now + 23_000, sshReattach: { midTurn: false } }, now + 8000);
  let s = r.read(now + 12_000, appStart);
  assert.deepEqual([s.sessions.map((x) => [x.id, x.active]), s.outcome?.kind], [[["r1", false]], "done"]);

  // a new turn does not show the last one again
  appendFileSync(join(copy, "r1.jsonl"), asst([{ type: "text", text: "done" }], now + 18_000).replace('"id":"msg_1"', '"id":"msg_1","stop_reason":"end_turn"'));
  put({ lastTurnEdgeAt: now + 20_000, latestUserFrameAt: now + 43_000, sshReattach: { midTurn: true } }, now + 20_000);
  assert.deepEqual(seen(now + 21_000), [["r1", true, "thinking", now + 20_000]]);

  // stopped by the user: neither done nor failed
  const before = r.read(now + 21_000, appStart).outcome?.at;
  put({ lastTurnEdgeAt: now + 25_000, lastTurnCutShort: true, sshReattach: { midTurn: false } }, now + 25_000);
  assert.equal(r.read(now + 26_000, appStart).outcome?.at, before);

  // failed
  put({ lastTurnEdgeAt: now + 30_000, sshReattach: { midTurn: true } }, now + 30_000);
  r.read(now + 31_000, appStart);
  put({ lastTurnEdgeAt: now + 35_000, errorAt: now + 35_000, sshReattach: { midTurn: false } }, now + 35_000);
  assert.equal(r.read(now + 36_000, appStart).outcome?.kind, "error");
});

test("SSH sessions: closed, archived, local and leftover records do not count", () => {
  const app = tmp();
  const dir = join(app, "claude-code-sessions", "account", "org");
  mkdirSync(dir, { recursive: true });
  const put = (id: string, o: object, at = now) => {
    const f = join(dir, `local_${id}.json`);
    writeFileSync(f, JSON.stringify({ cliSessionId: id, cwd: "/srv/demo", sshConfig: { sshHost: "h" }, sshRemoteProcessId: "p", lastTurnEdgeAt: now, sshReattach: { midTurn: true }, ...o }));
    utimesSync(f, at / 1000, at / 1000);
  };
  put("ok", {});
  put("closed", { sshRemoteProcessId: undefined, sshReattach: undefined, lastTurnEdgeAt: now });
  put("archived", { isArchived: true });
  put("local", { sshConfig: undefined });
  put("leftover", {}, now - 120_000);
  writeFileSync(join(dir, "local_half.json"), '{"cliSessionId":"half"');
  const ids = (start: number | null) => new SessionReader(tmp(), () => true, () => [app]).read(now + 1000, start).sessions.map((x) => x.id);
  assert.deepEqual(ids(now - 60_000), ["ok"]);
  assert.deepEqual(ids(null), []);
});

test("SSH sessions: archived in the middle of its work, gone at once", () => {
  const home = tmp();
  const app = tmp();
  const dir = join(app, "claude-code-sessions", "account", "org");
  const copy = join(home, "projects", "ssh-r1");
  mkdirSync(dir, { recursive: true });
  mkdirSync(copy, { recursive: true });
  const put = (isArchived: boolean) => writeFileSync(join(dir, "local_1.json"), JSON.stringify({ cliSessionId: "r1", isArchived, sshConfig: {}, sshRemoteProcessId: "p", lastTurnEdgeAt: now, sshReattach: { midTurn: true } }));
  put(false);
  writeFileSync(join(copy, "r1.jsonl"), asst([tool("1", "Edit")], now + 20_000)); // the other clock is ahead
  const r = new SessionReader(home, () => true, () => [app]);
  assert.equal(r.read(now + 1000, now - 60_000).sessions.length, 1);
  put(true);
  assert.deepEqual(r.read(now + 12_000, now - 60_000).sessions, []);
});

test("SSH sessions: without turn times in the record the transcript decides", () => {
  const home = tmp();
  const app = tmp();
  const dir = join(app, "claude-code-sessions", "account", "org");
  const copy = join(home, "projects", "ssh-r1");
  mkdirSync(dir, { recursive: true });
  mkdirSync(copy, { recursive: true });
  writeFileSync(join(dir, "local_1.json"), JSON.stringify({ cliSessionId: "r1", cwd: "/srv/demo", sshConfig: {}, sshRemoteProcessId: "p" }));
  writeFileSync(join(copy, "r1.jsonl"), asst([tool("1", "Edit")]));
  const s = new SessionReader(home, () => true, () => [app]).read(now + 1000, now - 60_000);
  assert.deepEqual(s.sessions.map((x) => [x.id, x.active, x.scene]), [["r1", true, "coding"]]);
});

test("card: one task, team, several, waiting, idle, closed", () => {
  const d = (s: Snapshot, cfg = TR_CFG) => decide(cfg, s, usage, now - 9e6, now);
  assert.equal(d(snap([session()]))!.art, "coding");
  assert.deepEqual(d(snap([session()]))!.lines, ["Opus 5.6", "⚡ 443 milyon token · ≈$412 · son 24 saat", "⏱️ 6 sa 20 dk · son 24 saat", "✏️ Satır +1.204 −310 · son 24 saat", "🔥 12 günlük seri"]);
  const team = d(snap([session({ agents: ["claude-haiku-5-5", "claude-haiku-5-5", "claude-sonnet-5-6"] })]))!;
  assert.equal(team.art, "team-3");
  assert.deepEqual([team.details, team.lines[0]], ["🪄 Opus 5.6 → 3 alt ajan", "2 Haiku · 1 Sonnet"]);
  assert.equal(d(snap(Array.from({ length: 9 }, () => session())))!.art, "multi-7");
  assert.equal(d(snap([session(), session({ scene: "waiting" })]))!.art, "waiting");
  assert.equal(d(snap([session({ active: false })]))!.art, "idle");
  assert.equal(d(snap([], { outcome: { kind: "done", at: now - 1000, model: null } }))!.art, "done");
  assert.equal(d(snap([], { outcome: { kind: "done", at: now - 1e6, model: null } }))!.art, "idle");
  assert.equal(decide(TR_CFG, snap([], { firstStart: null }), usage, null, now), null);
  assert.equal(d(snap([session()]))!.start, now - 9e6);
  assert.equal(d(snap([session()]), { ...TR_CFG, elapsedFrom: "work" })!.start, now - 5000);
});

test("agents: the title says who runs how many, the line what they are", () => {
  const crew = (n: number, model = "claude-sonnet-5-6") => Array<string>(n).fill(model);
  const d = (s: LiveSession[], cfg = TR_CFG) => decide(cfg, snap(s), usage, now, now)!;
  const small = session({ id: "s", agents: crew(3) });
  const big = session({ id: "b", agents: crew(32) });
  for (const order of [[small, big], [big, small]]) {
    const card = d(order);
    assert.deepEqual([card.state, card.art, card.details], ["team", "multi-2-13", "🪄 2× Opus 5.6 → 35 alt ajan"]);
    assert.deepEqual(card.lines.slice(0, 4), ["35 Sonnet", "Kod yazıyor", "⚡ 443 milyon token · ≈$412 · son 24 saat", "Kod yazıyor"]);
  }
  // what the other sessions do, each thing once
  assert.equal(d([session({ scene: "web" }), session({ scene: "web" }), session({ scene: "testing" }), session({ scene: "terminal" }), big]).lines[1], "İnternette geziyor · Test ediyor");
  const title = (s: LiveSession[], cfg = TR_CFG) => d(s, cfg).details.replace("🪄 ", "");
  assert.equal(title([small]), "Opus 5.6 → 3 alt ajan");
  assert.equal(title([small, session({ model: "claude-sonnet-5-6" })]), "Opus 5.6 · Sonnet 5.6 → 3 alt ajan");
  assert.equal(title([small, session({ model: "claude-sonnet-5-6" }), session({ model: "claude-haiku-5-5" })]), "3 oturum → 3 alt ajan", "too many names");
  const quiet = { ...TR_CFG, showModel: false };
  assert.deepEqual([title([small], quiet), title([small, session()], quiet)], ["Claude → 3 alt ajan", "2 oturum → 3 alt ajan"]);
  assert.equal(title([small, big], { ...TR_CFG, texts: { team: "{n} yardımcı" } }), "35 yardımcı");
  // the steps are those of the big one, and take turns with the others
  assert.deepEqual(d([small, { ...big, progress: { done: 1, total: 2 } }]).lines.slice(0, 5), ["▰▱ 1/2 adım", "35 Sonnet", "Kod yazıyor", "⚡ 443 milyon token · ≈$412 · son 24 saat", "▰▱ 1/2 adım"]);
  // nothing else on the card: both lines still get their turn
  const bare = { ...TR_CFG, showTokens: false, showCost: false, showTime: false, showLines: false, showStreak: false };
  assert.deepEqual(d([small, { ...big, progress: { done: 1, total: 2 } }], bare).lines, ["▰▱ 1/2 adım", "35 Sonnet", "Kod yazıyor"]);
  // the picture has every task and all agents
  const art = (...s: LiveSession[]) => d(s).art;
  assert.equal(art(small, session({ agents: crew(2) }), session()), "multi-3-5");
  assert.equal(art(small, session({ scene: "waiting" })), "multi-2-3");
  assert.equal(art(small), "team-3");
  assert.equal(decide({ ...TR_CFG, states: { team: { art: "coding" } } }, snap([small, big]), usage, now, now)!.art, "coding", "the user's choice wins");
  // without agents nobody is bigger
  assert.equal(d([session(), session()]).state, "multi");
});

test("a session that waits for an answer does not cover agents at work", () => {
  const asks = session({ scene: "waiting" });
  const works = session({ agents: [null, null] });
  const d = (...s: LiveSession[]) => decide(TR_CFG, snap(s), usage, now, now)!;
  assert.deepEqual([d(asks, works).state, d(asks, works).lines[1]], ["team", "1 oturum benden cevap bekliyor"]);
  const all = d(asks, works, session()).lines;
  assert.deepEqual([all[1], all[3]], ["Kod yazıyor", "1 oturum benden cevap bekliyor"]);
  assert.equal(d(asks, session()).state, "waiting");
  assert.equal(d({ ...works, scene: "waiting" }).state, "waiting");
  assert.equal(d({ ...works, scene: "waiting" }, session()).state, "waiting");
});

test("rank badge: off by default, a switch brings it back", () => {
  const assets = (cfg: Config) => toActivity(cfg, decide(cfg, snap([session()]), usage, now, now)!, usage, now).assets!;
  assert.deepEqual([assets(DEFAULTS).small_image, assets(DEFAULTS).small_text], [undefined, undefined]);
  const on = mergeConfig({ ...DEFAULTS, ...patchFor("showRank", DEFAULTS, now) });
  assert.match(assets(on).small_image!, /\/rank-3\.png/);
  assert.equal(assets(on).small_text, "Master · 23.3B tokens");
  const ui = (cfg: Config) => panelFor(cfg, { now, connected: true, user: null, card: null, usage, autostart: true });
  assert.deepEqual(ui({ ...DEFAULTS, lang: "tr" }).look.items.find((x) => x.id === "showRank"), { id: "showRank", label: "Rütbe", checked: false, note: "Resmin köşesinde bir rozet" });
  assert.deepEqual([ui(DEFAULTS).preview.states[0]!.badge, ui(on).preview.states[0]!.badge], ["", "rank-3.png"]);
});

test("the project name stays off the card by default", () => {
  const card = decide(TR_CFG, snap([session()]), usage, now, now)!;
  assert.ok(!JSON.stringify(toActivity(TR_CFG, card, usage, now)).includes("secret-project"));
  assert.ok(decide({ ...TR_CFG, showProject: true }, snap([session()]), usage, now, now)!.lines[0]!.includes("secret-project"));
});

test("names, picture addresses and merging of settings", () => {
  assert.equal(modelName("claude-opus-5-6[1m]"), "Opus 5.6");
  assert.equal(modelName("claude-haiku-4-5-20251001"), "Haiku 4.5");
  assert.equal(new Tongue("tr").compact(27_700_000).text, "27,7 milyon");
  assert.equal(new Tongue("en").compact(27_700_000).text, "27.7M");
  for (const id of ALL_ART) assert.ok(artUrl({ ...TR_CFG, artBaseUrl: "" }, id).startsWith(DEFAULTS.artBaseUrl));
  assert.equal(artUrl({ ...TR_CFG, artBaseUrl: "https://x.y/a/" }, "team-7"), "https://x.y/a/day/team-7.gif?v=5");
  const c = mergeConfig({ lang: "xx", rotateSec: "5", showProject: true, yok: 1 });
  assert.deepEqual([c.lang, c.rotateSec, c.showProject], ["auto", 20, true]);
});

test("usage: repeats count once, appending is incremental, the cache resumes", async () => {
  const root = tmp();
  const u = { input_tokens: 10, cache_read_input_tokens: 90, cache_creation_input_tokens: 0, output_tokens: 1 };
  writeFileSync(join(root, "a.jsonl"), asst([], now, {}, u) + asst([], now, {}, { ...u, output_tokens: 5 }));
  writeFileSync(join(root, "kopya.jsonl"), asst([], now, {}, u));
  const cache = join(root, "c", "cache.json");
  const s = new UsageScanner(root, cache);
  await s.scan(now);
  assert.equal(s.summary(now)!.month, 105);
  assert.equal(s.summary(now)!.streak, 1);
  const s2 = new UsageScanner(root, cache);
  appendFileSync(join(root, "a.jsonl"), asst([], now, {}, u).replace("msg_1", "msg_2"));
  await s2.scan(now);
  assert.equal(s2.summary(now)!.today, 206);
});

test("quick tool changes do not flicker, urgent states do not wait", () => {
  const card = (art: Card["art"]): Card => ({ state: art as Card["state"], art, details: art, lines: [art], hover: "", start: 0, costume: null });
  const s = new Steady();
  assert.equal(s.pick(card("coding"), 0).art, "coding");
  assert.equal(s.pick(card("terminal"), 1000).art, "coding");
  assert.equal(s.pick(card("terminal"), 5000).art, "coding");
  assert.equal(s.pick(card("terminal"), 7500).art, "terminal");
  assert.equal(s.pick(card("waiting"), 7600).art, "waiting");
});

test("every picture draws without broken numbers", () => {
  for (const th of THEMES) for (const id of ALL_ART) for (const t of [0, 0.37, 0.99]) assert.doesNotMatch(renderFrame(id, t, 320, th), /NaN|undefined|Infinity/);
});

test("step list: list, advance, out of order, end", () => {
  const p = new Plan();
  const U = "mcp__ccd_turn__update_plan";
  assert.equal(p.progress, null);
  p.apply(U, { items: [{ status: "in_progress" }, { status: "pending" }, { status: "pending" }, { status: "pending" }] });
  assert.deepEqual(p.progress, { done: 0, total: 4 });
  p.apply(U, { advance: true });
  p.apply(U, { done: [3], start: 4 });
  assert.deepEqual(p.progress, { done: 2, total: 4 });
  p.apply("mcp__ccd_turn__wrap_up", {});
  assert.deepEqual(p.progress, { done: 4, total: 4 });
  p.apply("TodoWrite", { todos: [{ status: "completed" }, { status: "pending" }] });
  assert.deepEqual(p.progress, { done: 1, total: 2 });
  assert.equal(bar({ done: 2, total: 4 }), "▰▰▱▱");
  assert.equal(bar({ done: 11, total: 12 }), "▰▰▰▰▰▰▰▱");
  assert.equal(bar({ done: 12, total: 12 }), "▰▰▰▰▰▰▰▰");
});

test("progress is on the card, the text of the steps is not", () => {
  const f = join(tmp(), "t.jsonl");
  writeFileSync(f, asst([tool("1", "mcp__ccd_turn__update_plan", { items: [{ content: "SECRET", status: "completed" }, { content: "SECRET", status: "in_progress" }] })]));
  const t = new Transcript(f);
  t.poll();
  const card = decide(TR_CFG, snap([session({ progress: t.plan.progress })]), usage, now, now)!;
  assert.deepEqual(card.lines.slice(0, 3), ["▰▱ 1/2 adım", "Opus 5.6", "▰▱ 1/2 adım"]);
  assert.ok(!JSON.stringify(card).includes("SECRET"));
  appendFileSync(f, JSON.stringify({ type: "user", timestamp: iso(now), message: { content: "<task-notification>" } }) + "\n");
  t.poll();
  assert.ok(t.plan.progress);
  appendFileSync(f, JSON.stringify({ type: "user", timestamp: iso(now), message: { content: "yeni iş" } }) + "\n");
  t.poll();
  assert.equal(t.plan.progress, null);
});

test("themes follow the clock and the date", () => {
  const at = (mo: number, d: number, h: number) => themeAt(new Date(2026, mo - 1, d, h).getTime());
  assert.deepEqual([at(6, 1, 5), at(6, 1, 6), at(6, 1, 11), at(6, 1, 22)], ["night", "morning", "day", "night"]);
  assert.deepEqual([at(12, 19, 12), at(12, 20, 12), at(12, 31, 23), at(1, 3, 8), at(1, 4, 12)], ["day", "snow", "snow", "snow", "day"]);
});

test("panel: hiding, snoozing, statistics and settings", () => {
  const c = { ...TR_CFG, showRank: true };
  const card = decide(c, snap([session({ progress: { done: 2, total: 5 } })]), usage, now, now);
  const ui = (x = c) => panelFor(x, { now, connected: true, user: "ada", card, usage, autostart: true });
  assert.deepEqual([ui().summary, ui().details, ui().line, ui().art], ["Kod yazıyor", "Kod yazıyor", "Opus 5.6", "day/coding-opus.gif"]);
  assert.deepEqual(ui().progress, { done: 2, total: 5, label: "2/5" });
  assert.deepEqual(ui().stats.map((s) => s.value), ["443 milyon", "6:20", "12 gün"]);
  assert.deepEqual(ui({ ...c, lang: "en" }).stats[0], { label: "24 hours", value: "443M" });
  // every button of the panel does something
  for (const id of [...ui().chips.items, ...ui().look.items, ...ui().tone.items, ...ui().switches].map((x) => x.id)) assert.ok(id === "autostart" || patchFor(id, c, now), id);
  const off = { ...c, ...patchFor("show", c, now) };
  assert.equal(isHidden(off, now), true);
  assert.deepEqual([ui(off).visible, ui(off).show.checked], [false, false]);
  assert.equal(isHidden({ ...off, ...patchFor("show", off, now) }, now), false);
  const nap = { ...c, ...patchFor("snooze", c, now) };
  assert.equal(isHidden(nap, now + 59 * 60_000), true);
  assert.equal(isHidden(nap, now + 61 * 60_000), false);
  assert.equal(ui(nap).snooze.label, "Şimdi göster");
  assert.match(ui(nap).note, /^1 sa kaldı · dönüş \d\d:\d\d$/);
  assert.deepEqual([ui().state, ui().note, ui(off).state, ui(nap).state], ["live", "ada hesabında", "hidden", "hidden"]);
  assert.equal(panelFor(c, { now, connected: false, user: null, card, usage, autostart: true }).state, "waiting");
  const a = toActivity(c, card!, usage, now);
  const shown = panelFor(c, { now, connected: true, user: "ada", card, usage, autostart: true, activity: a }).discord;
  assert.deepEqual([shown.heading, shown.name, shown.details, shown.state, shown.hover, shown.badge], [LOCALES[c.cardLang === "auto" ? "en" : c.cardLang].playing, a.name, a.details, a.state, a.assets!.large_text, "rank-3.png"]);
  const gone = panelFor(c, { now, connected: true, user: "ada", card: null, usage, autostart: true });
  assert.deepEqual([gone.state, gone.visible, gone.status, gone.note, gone.summary, gone.details], ["closed", false, "Claude kapalı", "Claude açılınca görünecek", "Claude kapalı", ""]);
  const quiet = panelFor(c, { now, connected: true, user: "ada", card: null, usage, autostart: true, open: true });
  assert.deepEqual([quiet.state, quiet.visible, quiet.status], ["hidden", false, "Kart gizli"]);
  assert.equal(isHidden({ ...nap, ...patchFor("snooze", nap, now) }, now), false);
  assert.deepEqual(patchFor("showProject", c, now), { showProject: true });
  assert.deepEqual(patchFor("lang:en", c, now), { lang: "en" });
  assert.deepEqual(patchFor("friends", c, now), { statusDisplay: "details" });
  assert.equal(patchFor("clientId", c, now), null);
  assert.equal(plain("🎪 3 işi birden yürütüyor"), "3 işi birden yürütüyor");
});

test("costumes follow the model, scenes with their own hat are shared", () => {
  const url = (o: Partial<LiveSession>, cfg = DEFAULTS) => toActivity(cfg, decide(cfg, snap([session(o)]), usage, now, now)!, usage, now).assets!.large_image!;
  assert.match(url({}), /\/day\/coding-opus\.gif/);
  assert.match(url({ model: "claude-haiku-5-5", scene: "web" }), /\/day\/web-haiku\.gif/);
  assert.match(url({ model: null }), /\/day\/coding\.gif/);
  assert.match(url({ scene: "tools" }), /\/day\/tools\.gif/);
  assert.match(url({ agents: [null, null] }), /\/day\/team-2-opus\.gif/);
  assert.match(url({}, { ...TR_CFG, costumes: false }), /\/day\/coding\.gif/);
});

test("celebrations: record and streak once a day, never over the waiting scene", () => {
  const f = join(tmp(), "c.json");
  const c = new Celebrations(f);
  const big = { ...usage, today: 1.2e9 };
  assert.equal(c.current(usage, now, 1000), null);
  assert.equal(c.current(big, now, 1000), "record");
  assert.equal(c.current(big, now + 999, 1000), "record");
  assert.equal(c.current(big, now + 1001, 1000), null);
  assert.equal(new Celebrations(f).current(big, now + 2000, 1000), null);
  assert.equal(new Celebrations(null).current({ ...usage, streak: 50 }, now, 1000), "streak");
  assert.equal(new Celebrations(null).current({ ...usage, record: 0, today: 5 }, now, 1000), null);
  assert.deepEqual([7, 8, 100, 125, 150, 365].map(isMilestone), [true, false, true, false, true, true]);
  const card = decide(TR_CFG, snap([session()]), big, now, now, "record")!;
  assert.deepEqual([card.art, card.details, card.lines[0]], ["record", "🏆 Yeni günlük rekor!", "⚡ 1,2 milyar token · bugün"]);
  assert.equal(decide(TR_CFG, snap([session({ scene: "waiting" })]), big, now, now, "record")!.art, "waiting");
});

test("the first scan reads the whole history: streaks over 30 days, record and time", async () => {
  const root = tmp();
  const day = 86_400_000;
  let out = "";
  for (let i = 0; i < 45; i++) out += asst([], now - i * day, {}, { input_tokens: i === 40 ? 900 : 10, output_tokens: 1 }).replace("msg_1", `m${i}`);
  for (const m of [3, 6, 60]) out += asst([], now - m * 60_000, {}, { input_tokens: 1, output_tokens: 0 }).replace("msg_1", `d${m}`);
  writeFileSync(join(root, "a.jsonl"), out);
  const s = new UsageScanner(root, null);
  await s.scan(now);
  const u = s.summary(now)!;
  assert.deepEqual([u.streak, u.record, u.last24.minutes], [45, 901, 8]);
});

test("languages: every text is there, placeholders intact, card lines short", () => {
  const walk = (a: unknown, b: unknown, at: string): void => {
    if (typeof b === "string") {
      const marks = (x: string) => (x.match(/\{\w+\}/g) ?? []).sort().join();
      const text = typeof a === "string" ? [a] : Object.values(a as object);
      for (const x of text) {
        assert.ok(x && x.length < (at.endsWith("Fix") ? 280 : 70), at);
        assert.equal(marks(x), marks(b), at);
      }
    } else for (const [k, v] of Object.entries(b as object)) if (k !== "one") walk(typeof a === "string" ? a : ((a as Record<string, unknown>)[k] ?? a), v, `${at}.${k}`);
  };
  assert.ok(LANGS.length >= 16);
  for (const l of LANGS) {
    walk(LOCALES[l], LOCALES.en, l);
    walk(DOCTOR[l], DOCTOR.en, `${l} doctor`);
    assert.equal(LOCALES[l].musing.length, 6);
    const c = { ...DEFAULTS, cardLang: l };
    const card = decide(c, snap([session({ agents: ["claude-sonnet-5-6", null], progress: { done: 1, total: 3 } })]), usage, now, now)!;
    const busy = snap([session({ agents: Array<null>(32).fill(null) }), session({ agents: [null, null, null] }), session({ scene: "waiting" })]);
    const team = decide(c, busy, usage, now, now)!;
    for (const x of [card.details, ...card.lines, team.details, ...team.lines]) assert.ok(x.length <= 60 && !/[{}]|undefined/.test(x), `${l}: ${x}`);
    const hover = toActivity(c, decide(c, snap([session({ since: now - 72 * 60_000 })]), usage, now, now)!, usage, now).assets!.large_text!;
    assert.ok(hover.length < 128 && !/[{}]|undefined/.test(hover), `${l}: ${hover}`);
  }
});

test("the language is picked by itself, English for unknown ones", () => {
  const pick = (env: Record<string, string>) => systemLang(env as NodeJS.ProcessEnv);
  assert.equal(pick({ BUSYCRAB_LANG: "tr-TR", LANG: "de_DE.UTF-8" }), "tr");
  assert.equal(pick({ LANG: "pt_BR.UTF-8" }), "pt");
  assert.equal(pick({ BUSYCRAB_LANG: "zh-Hans-CN" }), "zh");
  assert.equal(pick({ BUSYCRAB_LANG: "sv-SE" }), "en");
  assert.equal(new Tongue("ru").plural(LOCALES.ru.agents, 22), "22 субагента");
  assert.equal(new Tongue("ja").compact(5.32e9).text, "53.2億");
  assert.deepEqual(patchFor("lang:auto", DEFAULTS, now), { lang: "auto" });
  assert.deepEqual(patchFor("card:tr", DEFAULTS, now), { cardLang: "tr" });
  // the card is English by default, the panel is separate
  assert.equal(decide({ ...DEFAULTS, lang: "tr" }, snap([session()]), null, now, now)!.details, "Writing code");
  assert.equal(patchFor("lang:xx", DEFAULTS, now), null);
});

test("tone: no emoji in plain, own titles in chaotic, same lines at night", () => {
  const night = new Date(2026, 5, 10, 23, 30).getTime();
  const at = (tone: Config["tone"], when = now) => decide({ ...DEFAULTS, tone }, snap([session()]), usage, when, when)!;
  assert.equal(at("plain").details, "Writing code");
  assert.equal(at("chaotic").details, "⌨️ Coding without a seatbelt");
  for (const tone of ["plain", "playful", "chaotic"] as const) assert.deepEqual(at(tone, night).lines, at(tone).lines);
  assert.doesNotMatch(at("plain").lines.join(""), /\p{Extended_Pictographic}/u);
});

test("own texts: title, own line, numbers and reset", () => {
  let c: Config = { ...DEFAULTS };
  const set = (cmd: string) => void (c = { ...c, ...patchFor(cmd, c, now) });
  set("text:coding=  Kendi   yazım = 🦀 ");
  set("text:ownLine={rank}, {tokens}, {streak}, {yok}");
  set("text:appName=Atölyem");
  const card = decide(c, snap([session()]), usage, now, now)!;
  assert.equal(card.details, "Kendi yazım = 🦀");
  assert.ok(card.lines.includes("Master, 443M, 12, {yok}"), card.lines.join(" / "));
  assert.equal(c.appName, "Atölyem");
  set("text:coding=");
  assert.deepEqual(c.texts, {});
  assert.equal(patchFor("text:clientId=1", c, now), null);
  assert.equal((patchFor(`text:done=${"a".repeat(500)}`, c, now)!.texts as Record<string, string>).done!.length, 120);
  set("text-reset");
  assert.deepEqual([c.ownLine, c.appName], ["", DEFAULTS.appName]);
});

test("rank thresholds", () => {
  assert.deepEqual([0, 1e8 - 1, 1e8, 2.33e10, 1e12].map((n) => rankOf(n).level), [0, 0, 1, 3, 5]);
  assert.equal(rankOf(1e12).next, null);
});

test("start with Windows: the file has the path of this copy", { skip: process.platform !== "win32" }, () => {
  const old = process.env.APPDATA;
  process.env.APPDATA = mkdtempSync(join(tmpdir(), "busycrab-"));
  try {
    const dir = join(process.env.APPDATA, "Microsoft/Windows/Start Menu/Programs/Startup");
    mkdirSync(dir, { recursive: true });
    setAutostart(true);
    assert.equal(autostartEnabled(), true);
    const text = readFileSync(join(dir, "busycrab.vbs"), "utf16le");
    assert.match(text, /^\ufeffCreateObject\("WScript\.Shell"\)\.Run """[A-Z]:\\.+\\tray\\busycrab\.exe""", 0, False\r\n$/);
    setAutostart(false);
    assert.equal(autostartEnabled(), false);
  } finally {
    process.env.APPDATA = old;
  }
});

test("daily chart: no missing days, models add up, the axis covers the highest day", () => {
  const day = (n: number) => dayKey(now - n * 86_400_000);
  const h: History = {
    days: { [day(0)]: 300, [day(2)]: 700, [day(9)]: 500, [day(120)]: 100 },
    hours: {}, lines: { [day(0)]: [12, 3] as [number, number] }, worked: { [day(0)]: 95 }, costs: { [day(0)]: 1.5, [day(2)]: 2 },
    models: { [day(0)]: { "claude-opus-5-6": 200, "claude-haiku-5-5": 100 }, [day(2)]: { "claude-sonnet-5-6": 700 }, [day(9)]: { "claude-opus-5-6": 500 }, [day(120)]: { "claude-opus-5-5": 60, "claude-fable-5-2": 25, "claude-fable-5-1": 15 } },
  };
  const { daily } = statsView({ ...DEFAULTS, lang: "en" }, h, now);
  assert.equal(daily.days.length, 121);
  for (const d of daily.days) assert.equal(d.split.reduce((n, x) => n + x.tokens, 0), d.tokens, d.date);
  for (const r of daily.ranges) assert.equal(r.split.reduce((n, x) => n + x.tokens, 0), daily.days.slice(-r.count).reduce((n, d) => n + d.tokens, 0), r.id);
  assert.equal(daily.models.length, 5);
  assert.equal(daily.models.at(-1), "Other");
  const week = daily.ranges[0]!;
  assert.deepEqual([week.total, week.averageTokens, week.change, week.active, week.label], ["1K", 500, "+100%", "2/7", "7 days"]);
  assert.deepEqual(daily.ranges.slice(2).map((r) => r.change), ["", ""]);
  assert.deepEqual([daily.days.at(-1)!.time, daily.days.at(-1)!.lines], ["1h 35m", "+12 −3"]);
  for (const max of [1, 9, 37, 999, 1.76e9]) { const t = ticks(max); assert.ok(t.at(-1)! >= max && t.length >= 3 && t.length <= 5, `${max}: ${t}`); }
});

test("API cost: cache, long Haiku prompts, fast mode and unknown models", () => {
  const M = 1_000_000;
  const cost = (model: string, u: object, out = 0) => { const c = costOf(model, u); return Number((c.input + out * c.perOutput).toFixed(6)); };
  assert.equal(cost("claude-opus-5-6", { input_tokens: M, cache_read_input_tokens: M }, M), 24.2);
  assert.equal(cost("claude-opus-5-6", { cache_creation_input_tokens: 2 * M, cache_creation: { ephemeral_1h_input_tokens: M, ephemeral_5m_input_tokens: M } }), 13);
  assert.equal(cost("claude-opus-5-6", { cache_creation_input_tokens: M }), 5);
  assert.equal(cost("claude-haiku-5-5", { input_tokens: 100_000 }), 0.01);
  assert.equal(cost("claude-haiku-5-5", { input_tokens: 10_000, cache_read_input_tokens: 100_000 }), 0.01);
  assert.equal(cost("claude-haiku-4-5-20251001", { input_tokens: M }), 1);
  assert.equal(cost("claude-mythos-5-2", { input_tokens: M }), 8);
  assert.equal(cost("claude-opus-5-5", { input_tokens: M, speed: "fast" }, M), 48);
  assert.equal(cost("claude-opus-5-9", { input_tokens: M }), 4);
  assert.equal(cost("<synthetic>", { input_tokens: M }, M), 0);
  assert.equal(cost("claude-opus-5-6", { server_tool_use: { web_search_requests: 3 } }), 0.03);
});

test("picture tooltip: who works, then the tokens and the cost of the last 24 hours", () => {
  const plain: Config = { ...DEFAULTS, cardLang: "tr", tone: "plain" };
  const text = (list: LiveSession[], c: Partial<Config> = {}) => { const cfg = { ...plain, ...c }; return toActivity(cfg, decide(cfg, snap(list), usage, now, now)!, usage, now).assets!.large_text!.replaceAll("\u00a0", " ").split("\n"); };
  const crew = (n: number, model: string | null) => Array<string | null>(n).fill(model);
  const spent = ["443 milyon token · ≈$412", "son 24 saat"];
  const busy = [session({ agents: [...crew(4, "claude-opus-5-6"), ...crew(3, "claude-fable-5-2")] }), session({ agents: crew(1, "claude-fable-5-2") }), session()];
  assert.deepEqual(text(busy), ["7× Opus 5.6 · 4× Fable 5.2", ...spent]);
  assert.deepEqual(text([session({ agents: crew(1, "claude-fable-5-2") })]), ["1× Opus 5.6 · 1× Fable 5.2", ...spent]);
  assert.deepEqual(text(busy, { showModel: false }), ["3 oturum · 8 alt ajan", ...spent]);
  assert.deepEqual(text([session({ agents: crew(2, null) })]), ["3× Opus 5.6", ...spent], "an unknown model is that of the session");
  // no agents: the sessions
  assert.deepEqual(text([session(), session(), session({ model: "claude-sonnet-5-6" })]), ["2× Opus 5.6 · 1× Sonnet 5.6", ...spent]);
  assert.deepEqual(text([session({ since: now - 12 * 60_000 })]), ["Opus 5.6", ...spent]);
  assert.deepEqual(text([session()], { showModel: false }), ["Claude", ...spent]);
  // each part can be off
  assert.deepEqual(text(busy, { showCost: false }), ["7× Opus 5.6 · 4× Fable 5.2", "443 milyon token", "son 24 saat"]);
  assert.deepEqual(text(busy, { showCost: false, showTokens: false }), ["7× Opus 5.6 · 4× Fable 5.2"]);
});

test("the last 24 hours do not reset at midnight and drop what is older", async () => {
  const root = tmp();
  const late = new Date(2026, 5, 10, 0, 30).getTime();
  const hour = 3_600_000;
  const edit = (at: number, id: string) => `${JSON.stringify({ type: "user", timestamp: new Date(at).toISOString(), message: { content: [{ type: "tool_result", tool_use_id: id }] }, toolUseResult: { structuredPatch: [{ lines: ["+a", "+b", "-c", " d"] }] } })}\n`;
  const say = (at: number, id: string, tokens: number) => asst([], at, {}, { input_tokens: tokens, output_tokens: 0 }).replace("msg_1", id);
  writeFileSync(join(root, "a.jsonl"), say(late - 25 * hour, "old", 1000) + edit(late - 25 * hour, "t0") + say(late - 23 * hour, "m1", 10) + edit(late - 2 * hour, "t1") + say(late - 60_000, "m2", 5));
  const s = new UsageScanner(root, null);
  await s.scan(late);
  const u = s.summary(late)!;
  assert.deepEqual([u.today, u.last24.tokens, u.last24.added, u.last24.removed, u.last24.minutes], [5, 15, 2, 1, 2]);
  assert.equal(s.summary(late + 2 * hour)!.last24.tokens, 5);
});

test("settings of one state: text, lines, animation, off and reset", () => {
  let c: Config = { ...DEFAULTS };
  const set = (cmd: string) => {
    const patch = patchFor(cmd, c, now);
    assert.ok(patch, cmd);
    c = mergeConfig(JSON.parse(JSON.stringify({ ...c, ...patch })));
  };
  const card = (o: Partial<LiveSession> = {}, p: "record" | "streak" | null = null) => decide(c, snap([session(o)]), usage, now, now, p);
  const view = (id: string) => panelFor(c, { now, connected: true, user: null, card: card({ progress: { done: 1, total: 4 } }), usage, autostart: true, model: "claude-opus-5-6" }).preview.states.find((x) => x.id === id)!;
  // the preview is the real card
  const real = card({ progress: { done: 1, total: 4 } })!;
  assert.deepEqual([view("coding").details, view("coding").lines, view("coding").art], [real.details, [...new Set(real.lines)], "day/coding-opus.gif"]);
  // every button of every state has an effect, twice brings it back
  for (const s of panelFor(c, { now, connected: true, user: null, card: null, usage, autostart: true }).preview.states) {
    assert.ok(s.details && s.lines[0], s.id);
    for (const t of [...s.parts, s.shown]) {
      const before = view(s.id);
      set(t.id);
      const flipped = [...view(s.id).parts, view(s.id).shown].find((x) => x.id === t.id)!;
      assert.equal(flipped.checked, !t.checked, t.id);
      assert.equal(view(s.id).custom, true, t.id);
      if (t !== s.shown && t.id.split(":")[2] !== "showProject") assert.notDeepEqual([view(s.id).lines, view(s.id).hover], [before.lines, before.hover], t.id);
      set(t.id);
      assert.deepEqual(c.states, {}, t.id);
    }
  }
  set("text:coding={model} ile kod, {n}");
  set("state:coding:ownLine=Bugün {tokens}");
  for (const x of ["showModel", "showTokens", "showCost", "showTime", "showLines", "showStreak"]) set(`state:coding:${x}`);
  assert.deepEqual([card()!.details, card()!.lines], ["Opus 5.6 ile kod, 1", ["Bugün 443M"]]);
  assert.equal(card({ scene: "web" })!.lines[0], "Opus 5.6");
  // a later change of the general settings reaches every state that has no opinion
  set("showModel");
  assert.notEqual(card({ scene: "web" })!.lines[0], "Opus 5.6");
  set("showModel");
  set("state:coding:art:web");
  set("state:coding:costume:haiku");
  set("state:coding:background:night");
  assert.equal(view("coding").art, "night/web-haiku.gif");
  assert.match(toActivity(c, card()!, usage, now).assets!.large_image!, /\/night\/web-haiku\.gif/);
  set("state:coding:costume:general");
  assert.equal(view("coding").art, "night/web-opus.gif");
  set("state:coding:art:coding");
  assert.equal(c.states.coding!.art, undefined);
  set("state:coding:art:team");
  assert.equal(card()!.art, "team-3");
  set("state:coding:shown");
  assert.equal(card(), null);
  assert.ok(view("coding").details);
  assert.ok(card({ scene: "web" }));
  set("state:record:shown");
  assert.equal(card({ scene: "web" }, "record")!.state, "web");
  assert.equal(card({ scene: "web" }, "streak")!.state, "streak");
  set("celebrate");
  set("state:record:shown");
  assert.deepEqual([view("record").shown.checked, view("streak").shown.checked], [true, false]);
  set("state:coding:reset");
  assert.deepEqual([c.states.coding, c.texts, view("coding").custom], [undefined, {}, false]);
  for (const bad of ["state:x:reset", "state:coding:clientId", "state:coding:art:x", "state:coding:costume:x", "state:multi:showProject", "state:coding:background:x"]) assert.equal(patchFor(bad, c, now), null, bad);
  assert.deepEqual(mergeConfig({ states: { coding: { parts: { showModel: 1, x: true }, art: "../x", off: "yes", ownLine: 5 }, constructor: { off: true }, web: null } }).states, {});
});

test("every switch says what it puts on the card and on which page that is", () => {
  const c = mergeConfig({ ...DEFAULTS, showProject: true, showStreak: false });
  const view = (cfg: Config) => panelFor(cfg, { now, connected: true, user: null, card: null, usage, autostart: true, model: "claude-opus-5-6" }).preview;
  const all = view(c).general;
  const notes = Object.fromEntries(all.parts.map((x) => [x.id, x.note]));
  assert.deepEqual(notes, {
    showModel: "Opus 5.6", showProgress: "▰▰▰▱▱ 3/5 steps", showTokens: "443M tokens · last 24 hours", showCost: "≈$412 · last 24 hours",
    showTime: "6h 20m · last 24 hours", showLines: "Lines +1,204 −310 · last 24 hours", showStreak: "12 day streak", showProject: "Opus 5.6 · my-app",
  });
  // tokens and cost share a page, and so do the model and the project; what is off has none
  const at = Object.fromEntries(all.parts.map((x) => [x.id, all.lines[x.at!] ?? null]));
  assert.deepEqual([at.showModel, at.showProject, at.showTokens, at.showCost, at.showStreak], ["Opus 5.6 · my-app", "Opus 5.6 · my-app", "443M tokens · ≈$412 · last 24 hours", "443M tokens · ≈$412 · last 24 hours", null]);
  assert.match(at.showProgress!, /^▰/);
  // the settings of one state do not touch the general card
  const own = view(mergeConfig({ ...c, texts: { coding: "mine" }, states: { coding: { art: "web", parts: { showModel: false } } } }));
  assert.deepEqual([own.general.details, own.general.art, own.general.lines], [all.details, all.art, all.lines]);
  for (const tone of ["plain", "playful", "chaotic"] as const) for (const s of [all, ...view({ ...c, tone }).states]) for (const x of s.parts) {
    assert.ok(x.note, `${s.id} ${x.id}`);
    assert.equal(x.checked, x.at! >= 0, `${tone} ${s.id} ${x.id}`);
  }
});

test("look and tone explain themselves", () => {
  const p = panelFor({ ...DEFAULTS, lang: "tr" }, { now, connected: true, user: null, card: null, usage, autostart: true });
  assert.ok(p.look.items.every((x) => x.note));
  assert.deepEqual(p.tone.items.map((x) => x.note), ["Writing code", "⌨️ Writing code", "⌨️ Coding without a seatbelt"]);
});

test("layout: order and place are kept, broken data falls back", () => {
  const c = TR_CFG;
  const view = (cfg: Config) => panelFor(cfg, { now, connected: true, user: null, card: null, usage, autostart: false }).layout;
  const base = view(c);
  assert.deepEqual([base.custom, base.pages.map((p) => p.id), base.blocks.filter((b) => b.place === "side").map((b) => b.id)], [false, ["card", "animations", "stats", "settings"], ["status", "calendar", "numbers", "rank"]]);
  assert.ok([...base.pages, ...base.blocks].every((x) => x.label));
  const send = (x: unknown): Config => mergeConfig(JSON.parse(JSON.stringify({ ...c, ...patchFor(`layout:${JSON.stringify(x)}`, c, now) })));
  assert.deepEqual(send({ pages: base.pages, blocks: base.blocks }).layout, {}, "varsayılan ayrıca yazılmaz");
  const own = view(send({ pages: [{ id: "stats", shown: true }, { id: "settings", shown: false }, { id: "x" }, { id: "stats" }], blocks: [{ id: "hours", place: "side", half: true }, { id: "daily", place: "side", half: true }, { id: "doctor", place: "hidden" }, { id: "rank", place: "hidden" }, 7, null] }));
  assert.deepEqual([own.custom, own.pages.map((p) => [p.id, p.shown])], [true, [["stats", true], ["settings", true], ["card", true], ["animations", true]]]);
  const at = (id: string) => { const b = own.blocks.find((x) => x.id === id)!; return [b.place, b.half]; };
  assert.deepEqual([at("hours"), at("daily"), at("doctor"), at("rank"), at("week")], [["side", true], ["stats", false], ["settings", false], ["hidden", false], ["stats", false]]);
  assert.equal(own.blocks.length, base.blocks.length);
  for (const bad of ["layout:", "layout:{", "layout:null", "layout:[]", 'layout:{"pages":3}']) assert.ok(!patchFor(bad, c, now) || !view({ ...c, ...patchFor(bad, c, now) }).custom, bad);
  assert.deepEqual(patchFor("layout-reset", c, now), { layout: {} });
});

test("team picture: helpers circle at an even distance, so each of them can be counted", () => {
  for (let n = 2; n <= TEAM_MAX; n++) {
    const { rx, ry, size } = ring(n);
    for (let k = 0; k < 40; k++) {
      const at = (i: number) => { const a = onRing(rx, ry, i / n + k / 40); return [rx * Math.cos(a), ry * Math.sin(a)] as const; };
      const [a, b] = [at(0), at(1)];
      assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) >= 120 * size * 0.95, `${n} helpers, step ${k}`);
    }
  }
  // no jump where the loop closes
  assert.ok(Math.abs(onRing(103, 40, 0.999999)) - Math.PI * 2 < 0.01 && Math.abs(onRing(103, 40, 0)) < 0.01);
  // Clawd, one helper each and the small one next to the number
  const bodies = (n: number) => (renderFrame(`team-${n}`, 0.3).match(/M-60 -32H60/g) ?? []).length;
  for (let n = 1; n <= TEAM_MAX; n++) assert.equal(bodies(n), n + 2);
  assert.equal(bodies(TEAM_MAX + 1), TEAM_MAX + 2);
  assert.notEqual(renderFrame("team-12", 0.3), renderFrame("team-13", 0.3), "more than twelve has a plus");
});

test("juggling picture: the subagents fly behind the tasks", () => {
  const bodies = (id: Parameters<typeof renderFrame>[0]) => (renderFrame(id, 0.3).match(/M-60 -32H60/g) ?? []).length;
  assert.equal(bodies("multi-3"), 3);
  for (const [tasks, helpers] of [[2, 1], [3, 5], [6, 12]] as const) assert.equal(bodies(`multi-${tasks}-${helpers}`), tasks + helpers + 1);
  assert.equal(bodies("multi-4-30"), 4 + TEAM_MAX + 1);
  for (const th of THEMES) assert.doesNotMatch(renderFrame("multi-7-13", 0.99, 256, th), /NaN|undefined/);
});

test("sessions: an agent that gets a new message after it had finished works again", () => {
  const home = tmp();
  const dir = join(home, "projects", "p", "s1", "subagents");
  mkdirSync(dir, { recursive: true });
  mkdirSync(join(home, "sessions"), { recursive: true });
  writeFileSync(join(home, "sessions", "1.json"), JSON.stringify({ pid: 1, sessionId: "s1", cwd: "/x/demo", startedAt: Date.now() - 100_000, status: "busy" }));
  writeFileSync(join(home, "projects", "p", "s1.jsonl"), "");
  const meta = join(dir, "agent-1.meta.json");
  const put = (o: object, at: number) => { writeFileSync(meta, JSON.stringify(o)); utimesSync(meta, at, at); };
  writeFileSync(join(dir, "agent-1.jsonl"), "");
  const r = new SessionReader(home, () => true, () => []);
  const agents = () => r.read().sessions[0]!.agents;
  const at = Math.floor(Date.now() / 1000);
  put({ model: "fable", finished: true }, at - 60);
  assert.deepEqual([agents(), agents()], [[], []]);
  put({ model: "fable" }, at);
  assert.deepEqual(agents(), ["fable"]);
  put({ model: "fable", finished: true }, at + 1);
  assert.deepEqual(agents(), []);
});

test("sessions: the last line of an agent tells whether it still works", () => {
  const home = tmp();
  const dir = join(home, "projects", "p", "s1", "subagents", "workflows", "wf_1");
  mkdirSync(dir, { recursive: true });
  mkdirSync(join(home, "sessions"), { recursive: true });
  writeFileSync(join(home, "sessions", "1.json"), JSON.stringify({ pid: 1, sessionId: "s1", cwd: "/x/demo", startedAt: Date.now() - 3_600_000, status: "busy" }));
  writeFileSync(join(home, "projects", "p", "s1.jsonl"), "");
  const log = join(dir, "agent-1.jsonl");
  writeFileSync(join(dir, "agent-1.meta.json"), JSON.stringify({ model: "opus" }));
  const said = (content: unknown) => JSON.stringify({ type: "user", message: { content } }) + "\n";
  const r = new SessionReader(home, () => true, () => []);
  const count = (minutes = 0) => {
    const at = Date.now() / 1000 - minutes * 60;
    utimesSync(log, at, at);
    return r.read().sessions[0]!.agents.length;
  };
  writeFileSync(log, asst([tool("1", "StructuredOutput")]));
  assert.equal(count(), 1);
  // agents of a workflow end with their output, and no file says that they have finished
  appendFileSync(log, said([{ type: "tool_result", tool_use_id: "1", content: "Structured output provided successfully" }]));
  assert.equal(count(), 0);
  appendFileSync(log, said("one more thing"));
  assert.equal(count(), 1, "a new message");
  appendFileSync(log, said([{ type: "text", text: "[Request interrupted by user for tool use]" }]));
  assert.equal(count(), 0);
  // a long command writes nothing until it is done
  appendFileSync(log, asst([tool("2", "Bash")]));
  assert.equal(count(9), 1);
  assert.equal(count(16), 0);
  appendFileSync(log, said([{ type: "tool_result", tool_use_id: "2", content: "ok" }]));
  assert.equal(count(9), 0);
  assert.equal(count(1), 1);
});

test("sessions: the exact model of an agent comes from its transcript", () => {
  const home = tmp();
  const dir = join(home, "projects", "p", "s1", "subagents");
  mkdirSync(dir, { recursive: true });
  mkdirSync(join(home, "sessions"), { recursive: true });
  writeFileSync(join(home, "sessions", "1.json"), JSON.stringify({ pid: 1, sessionId: "s1", cwd: "/x/demo", startedAt: Date.now() - 100_000, status: "busy" }));
  writeFileSync(join(home, "projects", "p", "s1.jsonl"), asst([tool("1", "Read")]));
  writeFileSync(join(dir, "agent-1.meta.json"), JSON.stringify({ model: "opus" }));
  writeFileSync(join(dir, "agent-2.meta.json"), JSON.stringify({ model: "inherit" }));
  const log = join(dir, "agent-1.jsonl");
  // a long start, as when the agent gets the whole conversation
  writeFileSync(log, JSON.stringify({ type: "user", message: { content: "x".repeat(300_000) } }) + "\n");
  writeFileSync(join(dir, "agent-2.jsonl"), "");
  const r = new SessionReader(home, () => true, () => []);
  const own = r.read().sessions[0]!.model;
  assert.ok(own);
  assert.deepEqual(r.read().sessions[0]!.agents, ["opus", own], "until it has answered");
  appendFileSync(log, JSON.stringify({ type: "assistant", message: { model: "<synthetic>" } }) + "\n" + JSON.stringify({ type: "assistant", message: { model: "claude-opus-5-6" } }) + "\n");
  assert.deepEqual(r.read().sessions[0]!.agents, ["claude-opus-5-6", own]);
});

test("the live card shows what Discord has, the preview what comes next", () => {
  const cfg: Config = { ...DEFAULTS, tone: "plain", lang: "en", cardLang: "en" };
  const make = (s: LiveSession, start: number) => {
    const card = decide(cfg, snap([s]), usage, start, now)!;
    return { card, activity: toActivity(cfg, card, usage, now) };
  };
  const old = make(session({ scene: "testing" }), now - 2e6);
  const next = make(session({ scene: "coding" }), now - 1e6);
  const ui = (sent: typeof old.activity | null, card: Card | null = next.card) => panelFor(cfg, { now, connected: true, user: null, card, usage, autostart: true, activity: card && next.activity, sent });
  const p = ui(old.activity);
  assert.deepEqual([p.discord.details, p.details, p.art, p.start], [old.activity.details, old.card.details, ui(null, old.card).art.replace("coding", "testing"), old.card.start]);
  assert.deepEqual([p.preview.current, p.preview.states.find((x) => x.id === "coding")!.details], ["coding", next.card.details]);
  // nothing sent yet, or hidden: the card as it would be
  assert.deepEqual([ui(null).discord.details, ui(null).start], [next.activity.details, next.card.start]);
  // Claude is closed: no card, whatever Discord had
  assert.deepEqual([ui(old.activity, null).discord.details, ui(old.activity, null).art, ui(old.activity, null).start], ["", "", 0]);
});

test("the last card Discord accepted: not one that waits, was refused or belongs to an old connection", async () => {
  let refuse = false;
  const made: Array<EventEmitter & { close(reason: string): void }> = [];
  const ipcFactory = () => {
    const ipc = Object.assign(new EventEmitter(), {
      connect: async () => null,
      setActivity: async () => { if (refuse) throw new Error("refused"); },
      close(reason: string) { ipc.emit("close", reason); },
    });
    made.push(ipc);
    return ipc as unknown as DiscordIpc;
  };
  const c = new PresenceClient({ clientId: "1", ipcFactory, minGapMs: 60, maxWritesPerWindow: 1000, baseBackoffMs: 40 });
  const until = async (ok: () => boolean) => { for (let i = 0; !ok(); i++) { assert.ok(i < 300, "timeout"); await new Promise((r) => setTimeout(r, 10)); } };
  const has = () => c.status().applied?.details;
  c.start();
  c.set({ details: "one" });
  assert.equal(has(), undefined);
  await until(() => has() === "one");
  c.set({ details: "two" });
  assert.equal(has(), "one", "it waits for the limit");
  await until(() => has() === "two");
  refuse = true;
  c.set({ details: "three" });
  await until(() => c.status().lastError === "refused");
  assert.equal(has(), "two");
  made[0]!.close("gone");
  assert.equal(has(), undefined);
  refuse = false;
  await until(() => has() === "three");
  c.set(null);
  await until(() => has() === undefined);
  await c.stop();
});

test("preview: the state of right now is the live card, the others use the live sessions", () => {
  const cfg: Config = { ...DEFAULTS, tone: "plain", lang: "en" };
  const ui = (sessions: LiveSession[], c = cfg) => {
    const card = decide(c, snap(sessions), usage, now, now);
    const activity = card && toActivity(c, card, usage, now);
    const p = panelFor(c, { now, connected: true, user: null, card, usage, autostart: true, activity, model: "claude-opus-5-6", sessions }).preview;
    return { card: card!, activity: activity!, p, of: (id: string) => p.states.find((x) => x.id === id)! };
  };
  const crew = (n: number, model: string) => Array<string>(n).fill(model);
  const lead = session({ agents: [...crew(4, "claude-opus-5-6"), ...crew(2, "claude-fable-5-2")], project: "shop", progress: { done: 2, total: 7 } });
  const live = ui([lead, session({ scene: "testing", project: "game" })]);
  const team = live.of("team");
  assert.equal(live.p.current, "team");
  assert.deepEqual([team.details, team.lines, team.hover, team.art, team.label], [live.card.details, [...new Set(live.card.lines)], live.activity.assets!.large_text, "day/multi-2-6.gif", "Conducting 6 agents"]);
  assert.ok(team.lines.includes("4 Opus · 2 Fable"));
  const note = (x: { parts: Array<{ id: string; note?: string }> }, part: string) => x.parts.find((t) => t.id.endsWith(part))!.note;
  assert.deepEqual([note(team, "showModel"), note(team, "showProgress"), note(team, "showProject")], ["4 Opus · 2 Fable", "▰▰▱▱▱▱▱ 2/7 steps", "4 Opus · 2 Fable · shop"]);
  // a state that is not on: what the sessions know, in that state
  assert.deepEqual([note(live.of("coding"), "showProject"), note(live.of("testing"), "showProject")], ["Opus 5.6 · shop", "Opus 5.6 · game"]);
  assert.equal(live.of("multi").details, "Juggling 2 tasks");
  assert.equal(note(live.p.general, "showProgress"), "▰▰▱▱▱▱▱ 2/7 steps");
  // no steps in the live session: the switch still says what it does, but the card has no such page
  const bare = ui([session({ agents: crew(2, "claude-opus-5-6") })]).of("team");
  const step = bare.parts.find((x) => x.id.endsWith("showProgress"))!;
  assert.deepEqual([step.note, step.at, bare.lines.some((l) => /^▰/.test(l))], ["▰▰▰▱▱ 3/5 steps", -1, false]);
  // Claude is closed: an example, with the user's own model
  const closed = panelFor(cfg, { now, connected: true, user: null, card: null, usage, autostart: true, model: "claude-opus-5-6" }).preview.states.find((x) => x.id === "team")!;
  assert.deepEqual([closed.details, closed.label, closed.lines.includes("3 Opus")], ["Opus 5.6 → 3 subagents", "Conducting 3 agents", true]);
  // switched off, it is no longer on Discord but can still be seen
  const off = ui([lead], { ...cfg, states: { team: { off: true } } });
  assert.deepEqual([off.p.current, off.of("team").details], [null, "Opus 5.6 → 6 subagents"]);
});

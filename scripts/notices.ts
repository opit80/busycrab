// Writes THIRD-PARTY-NOTICES.txt: the licences of everything that is linked into the desktop app.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

interface Package { id: string; name: string; version: string; license: string | null; repository: string | null; authors: string[]; manifest_path: string }
interface Node { id: string; deps: Array<{ pkg: string; dep_kinds: Array<{ kind: string | null }> }> }

const root = fileURLToPath(new URL("../", import.meta.url));
const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"], { cwd: join(root, "app"), encoding: "utf8", maxBuffer: 1 << 28 })) as { packages: Package[]; resolve: { root: string; nodes: Node[] } };
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
// only normal dependencies end up in the program, not those for building or testing
const linked = new Set<string>();
const walk = (id: string): void => {
  if (linked.has(id)) return;
  linked.add(id);
  for (const d of nodes.get(id)?.deps ?? []) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg);
};
walk(meta.resolve.root);
linked.delete(meta.resolve.root);

/** For packages that name their licence but ship no text. */
const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

const texts = new Map<string, string[]>();
const list: string[] = [];
for (const p of meta.packages.filter((x) => linked.has(x.id)).sort((a, b) => a.name.localeCompare(b.name))) {
  const title = `${p.name} ${p.version}`;
  list.push(`${title}  (${p.license ?? "see below"})  ${p.repository ?? ""}`.trim());
  const dir = dirname(p.manifest_path);
  let found = false;
  for (const f of readdirSync(dir).filter((x) => /^(licen[cs]e|copying|notice|unlicense)/i.test(x) && !/\.(rs|toml)$/i.test(x))) {
    let text: string;
    try {
      text = readFileSync(join(dir, f), "utf8").replace(/\r/g, "").trim();
    } catch {
      continue; // a folder of that name
    }
    if (!text) continue;
    found = true;
    texts.set(text, [...(texts.get(text) ?? []), title]);
  }
  if (found) continue;
  if (!/\bMIT\b/.test(p.license ?? "")) throw new Error(`${title} (${p.license}) has no licence text; add it by hand`);
  const text = `MIT License\n\nCopyright (c) ${p.authors.map((a) => a.replace(/ <.*>/, "")).join(", ") || `the ${p.name} authors`}\n\n${MIT}`;
  texts.set(text, [...(texts.get(text) ?? []), title]);
}
const line = "=".repeat(78);
const out = [
  "Busycrab's desktop app contains the following Rust packages.",
  "", ...list, "",
  ...[...texts].flatMap(([text, names]) => [line, [...new Set(names)].join(", "), line, "", text, ""]),
].join("\n");
writeFileSync(join(root, "THIRD-PARTY-NOTICES.txt"), out);
console.log(`${list.length} packages, ${texts.size} texts, ${(out.length / 1024).toFixed(0)} KB`);

#!/usr/bin/env node
// The licence texts of everything that ends up inside Ivy's program, in one file that is installed with it: nearly every
// one of them asks for exactly that. Written anew for each release by package-installer.mjs and package-msix.mjs.
//   node scripts/licenses.mjs <file>
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const texts = new Map(); // text -> whose it is
const without = [];

const add = (name, license, dir) => {
  const files = readdirSync(dir).filter((f) => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && !/\.(rs|js|ts)$/i.test(f));
  const found = files.map((f) => { try { return readFileSync(path.join(dir, f), 'utf8').replaceAll('\r\n', '\n').trim(); } catch { return ''; } }).filter(Boolean);
  if (!found.length) without.push(`${name}: ${license}`);
  for (const text of new Set(found)) {
    const same = text.replace(/\s+/g, ' ');
    if (!texts.has(same)) texts.set(same, { text, names: [] });
    texts.get(same).names.push(name);
  }
};

// Rust: what is linked into the Windows program, not what only helps to build it.
const cargo = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc'], { cwd: path.join(root, 'src-tauri'), maxBuffer: 1 << 28 }));
const nodes = new Map(cargo.resolve.nodes.map((n) => [n.id, n]));
const packages = new Map(cargo.packages.map((p) => [p.id, p]));
const seen = new Set();
const walk = (id) => {
  if (seen.has(id)) return;
  seen.add(id);
  for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg);
};
walk(cargo.resolve.root);
seen.delete(cargo.resolve.root);
for (const p of [...seen].map((id) => packages.get(id))) add(`${p.name} ${p.version}`, `${p.license ?? 'see its files'} (${p.authors.join(', ') || p.repository})`, path.dirname(p.manifest_path));
texts.set('llama.cpp', { text: readFileSync(path.join(root, 'LICENSES', 'llama.cpp.txt'), 'utf8').trim(), names: ['llama.cpp'] });
for (const h of ['miniaudio/miniaudio.h', 'stb/stb_image.h']) {
  // Both keep their terms at the end of the file.
  const code = readFileSync(path.join(root, 'src-tauri', 'vendor', 'llama-cpp-sys-2', 'llama.cpp', 'vendor', h), 'utf8').replaceAll('\r\n', '\n');
  texts.set(h, { text: code.slice(code.lastIndexOf('/*', code.search(/ALTERNATIVE (1|A) /))).replace(/^\/\*+|\*+\/\s*$/g, '').trim(), names: [`${path.basename(h, '.h')} (in llama.cpp)`] });
}

// The window: what the browser code is made of.
const js = new Set();
const need = (name) => {
  const dir = path.join(root, 'node_modules', name);
  if (js.has(name) || !existsSync(dir)) return;
  js.add(name);
  const p = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8'));
  add(`${name} ${p.version}`, p.license, dir);
  Object.keys(p.dependencies ?? {}).forEach(need);
};
['react', 'react-dom', 'motion', 'lucide-react', '@tauri-apps/api', 'tailwindcss', '@fontsource/gabarito', '@fontsource/unbounded'].forEach(need);

// The helper model is inside the setup file too.
texts.set('helper', {
  text: readFileSync(path.join(root, 'LICENSES', 'Apache-2.0.txt'), 'utf8').replaceAll('\r\n', '\n').trim(),
  names: ['ivy-helper-Q4_K_M.gguf, the helper model: Qwen3-ASR-1.7B-dflash2 by wilsonzheng0327 (huggingface.co), changed by the Ivy project: converted to GGUF and quantized to Q4_K_M'],
});

const line = '-'.repeat(100);
const groups = [...texts.values()].sort((a, b) => b.names.length - a.names.length).map(({ names, text }) => `${line}\n${names.sort().join(', ')}\n${line}\n\n${text}\n`);
writeFileSync(
  process.argv[2],
  [
    'Ivy stands on the work of many others. These are the licences of what is inside its program.\n' +
      'The other models, pictures, sounds and fonts: THIRD_PARTY_NOTICES.md at https://github.com/raj-7676/ivy-dictation\n',
    ...groups,
    `${line}\nWithout a licence file of their own, under these terms\n${line}\n\n${without.sort().join('\n')}\n`,
  ].join('\n'),
);
console.log(`Licences: ${seen.size} Rust packages, ${js.size} for the window, ${texts.size} different texts, ${without.length} without a file`);

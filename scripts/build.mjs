#!/usr/bin/env node
// `tauri build` for everything that leaves this PC: node scripts/build.mjs [options of `tauri build`]
// The program must not carry the folders of the PC it was built on. They have the user's name in them, and up to 0.4.0
// they were in it 650 times (every place where Rust or llama.cpp can stop with an error names its source file).
// Protection against misuse of the program itself (Control Flow Guard) is on for every build: .cargo/config.toml.
import { execFileSync } from 'node:child_process';
import { homedir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const rustflags = JSON.stringify([`--remap-path-prefix=${homedir()}=~`, `--remap-path-prefix=${root}=ivy`]);
execFileSync(
  process.execPath,
  [path.join(root, 'node_modules', '@tauri-apps', 'cli', 'tauri.js'), 'build', ...process.argv.slice(2), '--', '--config', `target.x86_64-pc-windows-msvc.rustflags=${rustflags}`],
  { cwd: root, stdio: 'inherit', env: { ...process.env, CL: `/FS /guard:cf /d1trimfile:${path.join(root, 'src-tauri')}\\` } },
);

import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const rootDir = resolve(__dirname, '..');
const srcBase = resolve(rootDir, 'node_modules/pdfjs-dist');
const destBase = resolve(rootDir, 'public/pdfjs');

const folders = ['wasm', 'cmaps', 'standard_fonts'];

for (const folder of folders) {
  const from = resolve(srcBase, folder);
  const to = resolve(destBase, folder);
  if (!existsSync(from)) {
    throw new Error(`Missing pdfjs-dist asset folder: ${from}`);
  }
  mkdirSync(to, { recursive: true });
  cpSync(from, to, { recursive: true, force: true });
}

console.log(`[kova-pdf] Synced pdfjs-dist offline assets (${folders.join(', ')}) -> public/pdfjs/`);

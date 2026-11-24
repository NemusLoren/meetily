#!/usr/bin/env node
// Prepara i file da pubblicare su GitHub Releases per l'aggiornamento automatico:
//   Trascrivi-Seduta_<versione>_<arch>.app.tar.gz   (aggiornamento, firmato con la chiave degli aggiornamenti)
//   Trascrivi-Seduta_<versione>_<arch>.app.tar.gz.sig
//   Trascrivi-Seduta_<versione>_<arch>.dmg          (per chi installa da zero)
//   latest.json                                     (l'app lo legge per sapere se c'è una versione nuova)
// Uso: node scripts/make-latest-json.mjs ["note di rilascio"]
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const conf = JSON.parse(readFileSync(resolve(here, '../src-tauri/tauri.conf.json'), 'utf8'));
const version = conf.version;
const repo = 'NemusLoren/meetily';
const arch = { arm64: 'aarch64', x64: 'x86_64' }[process.arch];
if (!arch) throw new Error(`Architettura non supportata: ${process.arch}`);
const notes = process.argv[2] || `Trascrivi Seduta ${version}`;

const bundle = resolve(here, '../../target/release/bundle');
const productName = conf.productName;
const tarball = join(bundle, 'macos', `${productName}.app.tar.gz`);
const sig = `${tarball}.sig`;
const dmg = join(bundle, 'dmg', `${productName}_${version}_${arch}.dmg`);
for (const f of [tarball, sig, dmg]) {
  if (!existsSync(f)) throw new Error(`File mancante: ${f}\nAvvia prima la build (scripts/release-macos.sh).`);
}

const base = `Trascrivi-Seduta_${version}_${arch}`;
const out = join(bundle, 'release', `v${version}`);
mkdirSync(out, { recursive: true });
copyFileSync(tarball, join(out, `${base}.app.tar.gz`));
copyFileSync(sig, join(out, `${base}.app.tar.gz.sig`));
copyFileSync(dmg, join(out, `${base}.dmg`));

const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    [`darwin-${arch}`]: {
      signature: readFileSync(sig, 'utf8').trim(),
      url: `https://github.com/${repo}/releases/download/v${version}/${base}.app.tar.gz`,
    },
  },
};
writeFileSync(join(out, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n');
console.log(`Pronto per la pubblicazione (tag v${version}):\n  ${out}`);

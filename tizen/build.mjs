// Baut die Tizen-App nach dist/ und packt sie auf Wunsch als .wgt.
//
//   node build.mjs          -> dist/
//   node build.mjs --wgt    -> dist/ und JellyRust-<Version>.wgt (unsigniert)
//   node build.mjs --serve  -> Entwicklungsserver auf http://localhost:8080

import { build, context } from 'esbuild';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateRawSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const dist = join(here, 'dist');
const args = process.argv.slice(2);

/** Version aus der Cargo.toml des Workspace, damit TV und PC gleich zählen. */
function version() {
  const cargo = readFileSync(join(here, '..', 'Cargo.toml'), 'utf8');
  const m = /\[workspace\.package\][^[]*?version\s*=\s*"([^"]+)"/s.exec(cargo);
  if (!m) throw new Error('Version in Cargo.toml nicht gefunden');
  return m[1];
}

const VERSION = version();

const common = {
  bundle: true,
  target: ['chrome69'],
  loader: { '.svg': 'text' },
  define: { __APP_VERSION__: JSON.stringify(VERSION) },
  logLevel: 'info',
};

function copyStatic() {
  mkdirSync(dist, { recursive: true });
  copyFileSync(join(here, 'static', 'index.html'), join(dist, 'index.html'));
  copyFileSync(join(here, '..', 'assets', 'jellyrust-512.png'), join(dist, 'icon.png'));
  const config = readFileSync(join(here, 'static', 'config.xml'), 'utf8').replace('@VERSION@', VERSION);
  writeFileSync(join(dist, 'config.xml'), config);
}

async function buildOnce() {
  rmSync(dist, { recursive: true, force: true });
  copyStatic();
  await build({ ...common, entryPoints: [join(here, 'src', 'main.ts')], outfile: join(dist, 'app.js'), format: 'iife', minify: true, sourcemap: false });
  await build({ ...common, entryPoints: [join(here, 'src', 'app.css')], outfile: join(dist, 'app.css'), minify: true });
}

// ---- .wgt (ZIP) ohne zusätzliche Abhängigkeiten ----

function listFiles(dir) {
  const out = [];
  for (const name of readdirSync(dir).sort()) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...listFiles(p));
    else out.push(p);
  }
  return out;
}

function zip(files, base) {
  const parts = [];
  const central = [];
  let offset = 0;
  // Feste Zeit, damit gleiche Quellen eine gleiche Datei ergeben
  const dosTime = 0;
  const dosDate = ((2024 - 1980) << 9) | (1 << 5) | 1;
  for (const file of files) {
    const name = Buffer.from(relative(base, file).split('\\').join('/'));
    const data = readFileSync(file);
    const comp = deflateRawSync(data, { level: 9 });
    const crc = crc32(data) >>> 0;
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6); // UTF-8-Namen
    local.writeUInt16LE(8, 8);
    local.writeUInt16LE(dosTime, 10);
    local.writeUInt16LE(dosDate, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(comp.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(name.length, 26);
    local.writeUInt16LE(0, 28);
    parts.push(local, name, comp);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50, 0);
    c.writeUInt16LE(20, 4);
    c.writeUInt16LE(20, 6);
    c.writeUInt16LE(0x0800, 8);
    c.writeUInt16LE(8, 10);
    c.writeUInt16LE(dosTime, 12);
    c.writeUInt16LE(dosDate, 14);
    c.writeUInt32LE(crc, 16);
    c.writeUInt32LE(comp.length, 20);
    c.writeUInt32LE(data.length, 24);
    c.writeUInt16LE(name.length, 28);
    c.writeUInt32LE(offset, 42);
    central.push(c, name);
    offset += local.length + name.length + comp.length;
  }
  const centralBuf = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(centralBuf.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, centralBuf, end]);
}

if (args.includes('--serve')) {
  copyStatic();
  const js = await context({ ...common, entryPoints: [join(here, 'src', 'main.ts')], outfile: join(dist, 'app.js'), format: 'iife', sourcemap: true });
  const css = await context({ ...common, entryPoints: [join(here, 'src', 'app.css')], outfile: join(dist, 'app.css') });
  await Promise.all([js.watch(), css.watch()]);
  const { port } = await js.serve({ servedir: dist, port: Number(process.env.PORT || 8080) });
  console.log(`JellyRust TV läuft auf http://localhost:${port} (Fenster auf 1920 x 1080 stellen)`);
} else {
  await buildOnce();
  if (args.includes('--wgt')) {
    const out = join(here, `JellyRust-${VERSION}.wgt`);
    writeFileSync(out, zip(listFiles(dist), dist));
    console.log(`Paket: ${relative(process.cwd(), out)}`);
  }
}

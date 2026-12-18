// Durchklick-Test im Browser bei 1920 x 1080, nur mit Pfeiltasten, OK und
// Zurück, gegen den Jellyfin-Testserver aus scripts/ci-jellyfin.sh.
//
//   JELLYFIN_URL=http://localhost:8096 node e2e/smoke.mjs
//
// Bildschirmfotos landen in e2e/out/.

import { createServer } from 'node:http';
import { mkdirSync, readFileSync, existsSync } from 'node:fs';
import { dirname, extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const here = dirname(fileURLToPath(import.meta.url));
const dist = join(here, '..', 'dist');
const out = join(here, 'out');
mkdirSync(out, { recursive: true });
const JF = (process.env.JELLYFIN_URL || 'http://localhost:8096').replace(/\/$/, '');
const USER = process.env.JELLYFIN_USER || 'jellyrust';
const PASS = process.env.JELLYFIN_PASS || 'test123';

if (!existsSync(join(dist, 'index.html'))) throw new Error('Erst "npm run build" ausführen');

const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.xml': 'text/xml' };
const server = createServer((req, res) => {
  const path = decodeURIComponent((req.url || '/').split('?')[0]);
  const file = join(dist, path === '/' ? 'index.html' : path);
  if (!file.startsWith(dist) || !existsSync(file)) {
    res.writeHead(404);
    res.end();
    return;
  }
  res.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream' });
  res.end(readFileSync(file));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const appUrl = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required'] });
const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
// Eingebaute Server-Adressen ersetzen: hier antwortet keine, also bleibt es bei der Eingabe
const DEAD = 'http://127.0.0.1:9';
await page.addInitScript((list) => { window.__JELLYRUST_SERVERS__ = list; }, [DEAD]);
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => {
  if (m.type() === 'error' && !/webapis\.js|Failed to load resource/.test(m.text())) errors.push(m.text());
});

let step = 0;
async function shot(name) {
  await page.waitForTimeout(700);
  await page.screenshot({ path: join(out, `${String(++step).padStart(2, '0')}-${name}.png`) });
}
async function key(k, n = 1, wait = 160) {
  for (let i = 0; i < n; i++) {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  }
}
async function focusedText() {
  return page.evaluate(() => document.querySelector('.focused')?.textContent?.trim() || '');
}
function check(cond, msg) {
  if (!cond) throw new Error('Prüfung fehlgeschlagen: ' + msg);
  console.log('ok -', msg);
}

try {
  await page.goto(appUrl);
  await page.waitForSelector('.login .input.focused');
  await shot('server');

  // Serveradresse: OK öffnet das Feld, tippen, OK verbindet
  await key('Enter');
  await page.keyboard.type(JF.replace(/^http:\/\//, ''));
  await key('Enter');
  await page.waitForSelector('.login-columns');
  await page.waitForSelector('.qc-code', { timeout: 10000 });
  await shot('anmelden');
  check(/^\d{6}$/.test(await page.textContent('.qc-code')), 'Quick-Connect-Code wird angezeigt');

  await key('Enter');
  await page.keyboard.type(USER);
  await key('Enter'); // weiter zum Passwort
  await key('Enter'); // Feld öffnen
  await page.keyboard.type(PASS);
  await key('Enter');
  await page.waitForSelector('.home .card', { timeout: 15000 });
  await page.waitForTimeout(1200);
  await shot('startseite');
  check((await page.$$('.home .row')).length >= 1, 'Startseite zeigt Reihen');
  check(!!(await page.$('.home .card.focused')), 'erste Karte hat den Fokus');

  // Nach oben in die Leiste und wieder zurück auf dieselbe Karte
  const before = await focusedText();
  await key('ArrowRight');
  const second = await focusedText();
  await key('ArrowUp', 3);
  check(!!(await page.$('.tab.focused')), 'Pfeil hoch erreicht die obere Leiste');
  await key('ArrowDown');
  check((await focusedText()) === second, 'zurück auf derselben Karte (Fokus gemerkt)');
  void before;

  // Filme-Bibliothek über die Leiste
  await key('ArrowUp');
  const tabs = await page.$$eval('.tab', (t) => t.map((x) => x.textContent.trim()));
  const filmeIdx = tabs.indexOf('Filme');
  check(filmeIdx > 0, 'Reiter „Filme“ vorhanden');
  await key('ArrowRight', filmeIdx);
  await key('Enter');
  await page.waitForSelector('.library .grid .card.focused', { timeout: 10000 });
  await page.waitForTimeout(800);
  await shot('bibliothek-filme');
  // Gleiche Abstände im Raster, auch wenn mehr als eine Reihe da ist
  const lefts = await page.$$eval('.library .grid .card', (cs) => cs.map((c) => c.offsetLeft));
  const firstRow = lefts.slice(0, Math.min(7, lefts.length));
  const gaps = firstRow.slice(1).map((l, i) => l - firstRow[i]);
  check(gaps.every((g) => Math.abs(g - gaps[0]) <= 1), 'Raster hat gleichmäßige Abstände: ' + gaps.join(','));
  if (lefts.length > 7) check(lefts[7] === lefts[0], 'zweite Rasterreihe beginnt bündig unter der ersten');

  // Film öffnen und abspielen
  await key('Enter');
  await page.waitForSelector('.detail .detail-actions .btn.focused', { timeout: 10000 });
  await page.waitForTimeout(800);
  await shot('film-details');
  check(/Abspielen|Fortsetzen/.test(await focusedText()), 'Abspielen hat auf der Detailseite den Fokus');

  await key('Enter');
  await page.waitForSelector('.player', { timeout: 10000 });
  await page.waitForFunction(() => !document.querySelector('.player-spinner') || document.querySelector('.player-spinner').classList.contains('hidden'), null, { timeout: 20000 });
  await page.waitForTimeout(2500);
  await shot('player-leiste');
  const playing = await page.evaluate(() => {
    const v = document.querySelector('video');
    return v ? { t: v.currentTime, paused: v.paused, err: v.error && v.error.code } : null;
  });
  console.log('Video:', JSON.stringify(playing));
  check(playing && !playing.err && playing.t > 0.5, 'Video läuft');

  // Leiste ausblenden, dann mit Rechts spulen (Vorschau erscheint)
  await key('Escape');
  await page.waitForTimeout(400);
  check(!!(await page.$('.osd.hidden')), 'Zurück blendet die Leiste aus');
  await key('ArrowRight', 1, 50);
  await page.waitForTimeout(150);
  await shot('player-spulen');
  check(!!(await page.$('.seekbar.focused')), 'Rechts spult und zeigt die Zeitleiste');
  await page.waitForTimeout(1200);

  // Untertitel-Menü öffnen und schließen
  await key('ArrowDown');
  await page.waitForTimeout(300);
  const btns = await page.$$eval('.osd-buttons .btn', (b) => b.map((x) => x.textContent.trim()));
  console.log('Player-Knöpfe:', btns.join(' | '));
  await key('Escape'); // Leiste weg
  await key('Escape'); // Player beenden
  await page.waitForSelector('.detail:not(.hidden)', { timeout: 10000 });
  await page.waitForTimeout(1500);
  await shot('nach-dem-abspielen');

  // Intro überspringen (Segmente vom Server nachgestellt): der Knopf bekommt
  // den Fokus, und OK überspringt auch bei ausgeblendeter Leiste.
  await page.route('**/MediaSegments/**', (route) =>
    route.fulfill({ contentType: 'application/json', body: JSON.stringify({ Items: [{ Type: 'Intro', StartTicks: 0, EndTicks: 17e7 }], TotalRecordCount: 1 }) }),
  );
  await page.waitForSelector('.detail .detail-actions .btn.focused');
  await key('Enter');
  await page.waitForSelector('.player .skip-btn:not(.hidden)', { timeout: 20000 });
  await page.waitForTimeout(500);
  await shot('intro-ueberspringen');
  check((await focusedText()).includes('Intro überspringen'), '„Intro überspringen“ hat den Fokus, auch mit Leiste');
  await key('Escape'); // Leiste weg
  await key('Enter');
  await page.waitForFunction(() => (document.querySelector('video')?.currentTime || 0) >= 16.5, null, { timeout: 5000 });
  check(true, 'OK überspringt das Intro');
  await page.waitForTimeout(600);
  check(!!(await page.$('.player .skip-btn.hidden')), 'Knopf verschwindet nach dem Überspringen');
  await page.unroute('**/MediaSegments/**');
  await page.waitForSelector('.detail:not(.hidden)', { timeout: 15000 });

  // Zurück zur Bibliothek, Zurück zur Leiste, Zurück zur Startseite
  await key('Escape');
  await page.waitForSelector('.library:not(.hidden)');
  await key('Escape');
  check(!!(await page.$('.tab.focused')), 'Zurück springt zuerst zur oberen Leiste');
  await key('Escape');
  await page.waitForSelector('.home', { timeout: 10000 });
  await page.waitForTimeout(1500);
  await shot('startseite-weiterschauen');

  // Serie: Staffeln und Folgen
  await key('ArrowUp', 3);
  const tabs2 = await page.$$eval('.tab', (t) => t.map((x) => x.textContent.trim()));
  await key('ArrowRight', tabs2.indexOf('Serien'));
  await key('Enter');
  await page.waitForSelector('.library .grid .card.focused', { timeout: 10000 });
  await key('Enter');
  await page.waitForSelector('.detail .chip', { timeout: 10000 });
  await page.waitForSelector('.detail .row.thumb .card', { timeout: 10000 });
  await key('ArrowDown', 2);
  await page.waitForTimeout(600);
  await shot('serie-folgen');
  check((await page.$$('.detail .row.thumb .card')).length >= 2, 'Folgen der Staffel werden gezeigt');
  check(!!(await page.$('.detail .row.thumb .card.focused')), 'Fokus auf einer Folge');
  await key('ArrowLeft', 3);

  // OK auf der Folge spielt sie ab; kurz vor Schluss kommt „Nächste Folge“
  await key('Enter');
  await page.waitForSelector('.player .nextup:not(.hidden)', { timeout: 30000 });
  await shot('naechste-folge');
  check(/F1/.test(await page.textContent('.osd-subtitle')), 'erste Folge läuft');
  check((await focusedText()).includes('Jetzt abspielen'), '„Jetzt abspielen“ hat den Fokus');
  await key('Enter');
  await page.waitForFunction(() => /F2/.test(document.querySelector('.osd-subtitle')?.textContent || ''), null, { timeout: 15000 });
  check(true, 'OK startet die nächste Folge');
  // Folgenauswahl unten in der Leiste
  await page.waitForTimeout(1500);
  await key('ArrowDown');
  await key('ArrowDown');
  await page.waitForSelector('.osd-episodes:not(.hidden) .card.current.focused', { timeout: 5000 });
  await shot('player-folgenauswahl');
  check(true, 'Pfeil runter öffnet die Folgenauswahl auf der laufenden Folge');
  await key('ArrowLeft');
  await key('Enter');
  await page.waitForFunction(() => /F1/.test(document.querySelector('.osd-subtitle')?.textContent || ''), null, { timeout: 15000 });
  check(true, 'OK in der Folgenauswahl spielt die gewählte Folge');
  await key('Escape');
  if (await page.$('.player')) await key('Escape');
  await page.waitForSelector('.detail:not(.hidden)', { timeout: 10000 });
  await key('Escape');
  await key('Escape');
  await key('Escape');

  // Suche mit Bildschirmtastatur
  await page.waitForSelector('.home');
  await key('ArrowUp', 3);
  const tabs3 = await page.$$eval('.tab', (t) => t.map((x) => x.textContent.trim()));
  await key('ArrowRight', tabs3.indexOf('Suche'));
  await key('Enter');
  await page.waitForSelector('.keyboard .key.focused');
    const typeLetter = async (letter) => {
    const idx = 'abcdefghijklmnopqrstuvwxyzäöüß1234567890'.indexOf(letter);
    const pos = await page.evaluate(() => Array.from(document.querySelectorAll('.keyboard .key')).indexOf(document.querySelector('.keyboard .key.focused')));
    const [r0, c0] = [Math.floor(pos / 6), pos % 6];
    const [r1, c1] = [Math.floor(idx / 6), idx % 6];
    if (r1 > r0) await key('ArrowDown', r1 - r0, 80);
    if (r1 < r0) await key('ArrowUp', r0 - r1, 80);
    if (c1 > c0) await key('ArrowRight', c1 - c0, 80);
    if (c1 < c0) await key('ArrowLeft', c0 - c1, 80);
    await key('Enter', 1, 80);
  };
  for (const l of 'te') await typeLetter(l);
  await page.waitForSelector('.search-results .card', { timeout: 10000 });
  await page.waitForTimeout(800);
  await shot('suche');
  const sections = await page.$$eval('.search-results .row-title', (t) => t.map((x) => x.textContent));
  check(sections.indexOf('Folgen') < 0, 'Suche schlägt keine einzelnen Folgen vor');

  // Einstellungen
  await key('ArrowUp', 6);
  const tabs4 = await page.$$eval('.tab', (t) => t.map((x) => x.textContent.trim()));
  const cur = tabs4.indexOf(await focusedText());
  await key('ArrowRight', tabs4.indexOf('Einstellungen') - cur);
  await key('Enter');
  await page.waitForSelector('.settings .setting');
  // Mit vielen Bibliotheken: der gewählte Reiter bleibt sichtbar, nicht unter Uhr/Profil
  check((await focusedText()).includes('Nächste Folge automatisch'), 'nach dem Reiterwechsel steht der Fokus im Inhalt');
  await key('ArrowUp', 4);
  check((await focusedText()) === 'Einstellungen', 'Pfeil hoch landet auf dem aktiven Reiter');
  await key('ArrowLeft', 2);
  await key('ArrowRight', 12);
  const tabBox = await page.$eval('.tab.focused', (t) => t.getBoundingClientRect().right);
  const userBox = await page.$eval('.settings .topbar-user', (u) => u.getBoundingClientRect().left);
  check(tabBox <= userBox, `letzter Reiter endet vor Uhr und Profil (${Math.round(tabBox)} <= ${Math.round(userBox)})`);
  await shot('leiste-letzter-reiter');
  await key('ArrowDown');
  await key('ArrowDown');
  await key('ArrowDown');
  await shot('einstellungen');

  // Frisch installiert: eine der eingebauten Adressen antwortet -> direkt Quick Connect
  const fresh = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  fresh.on('pageerror', (e) => errors.push(String(e)));
  await fresh.addInitScript((list) => { window.__JELLYRUST_SERVERS__ = list; }, [DEAD, JF]);
  await fresh.goto(appUrl.replace('127.0.0.1', 'localhost')); // eigener, leerer Speicher
  await fresh.waitForSelector('.qc-code', { timeout: 15000 });
  check((await fresh.$('.login .input[placeholder^="z. B."]')) === null, 'eingebaute Adresse gefunden, ohne Tippen direkt bei Quick Connect');
  await fresh.waitForTimeout(700);
  await fresh.screenshot({ path: join(out, `${String(++step).padStart(2, '0')}-server-gefunden.png`) });
  await fresh.close();

  check(errors.length === 0, 'keine Fehler in der Konsole' + (errors.length ? ': ' + errors.join(' / ') : ''));
  console.log('\nAlles gut. Bilder in', out);
} catch (e) {
  await page.screenshot({ path: join(out, 'fehler.png') }).catch(() => undefined);
  console.error(e);
  if (errors.length) console.error('Konsole:', errors.join('\n'));
  process.exitCode = 1;
} finally {
  await browser.close();
  server.close();
}
